use unify_rust_testing::time::*;

static TIME_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn time_test_lock() -> std::sync::MutexGuard<'static, ()> {
    TIME_TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner())
}

#[test]
fn original_cmedianfilter_input_median_sorted_and_fifo() {
    let mut filter = MedianFilter::new(5, 15);

    assert_eq!(filter.median(), 15);
    assert_eq!(filter.size(), 1);
    assert_eq!(filter.sorted(), vec![15]);

    filter.input(20); // original test `[15 20]`, median `(15+20)/2=17`
    assert_eq!(filter.median(), 17);
    filter.input(30); // `[15 20 30]`
    assert_eq!(filter.median(), 20);
    filter.input(3); // `[3 15 20 30]`, median `(15+20)/2=17`
    assert_eq!(filter.median(), 17);
    filter.input(7); // `[3 7 15 20 30]`
    assert_eq!(filter.median(), 15);
    assert_eq!(filter.size(), 5);
    assert_eq!(filter.sorted(), vec![3, 7, 15, 20, 30]);

    filter.input(18); // `[3 7 18 20 30]`, original FIFO drop `15`, add `18`
    assert_eq!(filter.median(), 18);
    assert_eq!(filter.sorted(), vec![3, 7, 18, 20, 30]);
    filter.input(0); // FIFO drop `20`, add `0`; `[0 3 7 18 30]`
    assert_eq!(filter.size(), 5);
    assert_eq!(filter.sorted(), vec![0, 3, 7, 18, 30]);
}

#[test]
fn original_cmedianfilter_even_integer_division_and_negative_values() {
    let mut filter = MedianFilter::new(4, 0);
    filter.input(1); // [0,1] median 0
    assert_eq!(filter.median(), 0);
    filter.input(3); // [0,1,3] median1
    assert_eq!(filter.median(), 1);
    filter.input(4); // [0,1,3,4] median (1+3)/2=2
    assert_eq!(filter.median(), 2);

    let mut filter = MedianFilter::new(4, -3);
    filter.input(-1); // [-3,-1] median -2
    assert_eq!(filter.median(), -2);
    filter.input(0); // [-3,-1,0] median -1
    assert_eq!(filter.median(), -1);
    filter.input(1); // [-3,-1,0,1] median (-1+0)/2=0 integer
    assert_eq!(filter.median(), 0);
}

#[test]
fn original_get_time_set_mock_time_get_adjusted_time_and_offset() {
    let _guard = time_test_lock();
    reset_time_for_testing();
    set_mock_time(1_000);
    assert_eq!(get_time(), 1_000);
    assert_eq!(get_adjusted_time(), 1_000);
    assert_eq!(get_time_offset(), 0);

    set_time_offset_for_testing(30);
    assert_eq!(get_time_offset(), 30);
    assert_eq!(get_adjusted_time(), 1_030);

    set_mock_time(0); // original `nMockTime` restore real time; don't assert wall time
    reset_time_for_testing();
}

#[test]
fn original_add_time_data_offset_sample_duplicate_median_and_unify_35_minute_cap() {
    let _guard = time_test_lock();
    reset_time_for_testing();
    set_mock_time(100);

    add_time_data("a", 160); // +60
    add_time_data("a", 100_000); // original duplicate `setKnown`, ignored
    add_time_data("b", 220); // +120
    add_time_data("c", 70); // -30
    add_time_data("d", 130); // +30
                             // Original initial `vValues=[0]`; four accepted samples reach `size=5`.
                             // `vSorted=[-30,0,30,60,120]`, `nMedian=30`, `nTimeOffset=30`.
    assert_eq!(get_time_offset(), 30);
    assert_eq!(get_adjusted_time(), 130);

    reset_time_for_testing();
    set_mock_time(100);
    add_time_data("a", 10_100); // +10_000
    add_time_data("b", 10_100);
    add_time_data("c", 10_100);
    add_time_data("d", 10_100);
    // `nMedian=10_000`; Unify rejects `abs64(nMedian) < 35*60`, sets zero.
    assert_eq!(get_time_offset(), 0);
    assert!(misc_warning().is_some()); // original `fDone` + `strMiscWarning`, no UI
    let warning_count = misc_warning().unwrap();
    add_time_data("e", 10_100); // size=6 not evaluated; warning not repeated
    assert_eq!(misc_warning(), Some(warning_count));
}

#[test]
fn original_add_time_data_unify_35_minute_cap_and_5_minute_fmatch() {
    let _guard = time_test_lock();
    reset_time_for_testing();
    set_mock_time(100);
    add_time_data("a", 160); // +60, within 5 minutes, but `nMedian` itself...
    add_time_data("b", 10_100); // +10_000
    add_time_data("c", 10_100);
    add_time_data("d", 10_100);
    // `vSorted=[0,60,10000,10000,10000]`, `nMedian=10000`, rejected.
    // `fMatch` finds nonzero `nOffset` `+60` within 5 minutes, so no `fDone`.
    assert_eq!(get_time_offset(), 0);
    assert!(misc_warning().is_none());

    reset_time_for_testing();
    set_mock_time(100);
    add_time_data("a", 100); // 0
    add_time_data("b", 10_100); // +10_000
    add_time_data("c", 10_100);
    add_time_data("d", 10_100);
    // `vSorted=[0,0,10000,10000,10000]`, `nMedian=10000`, rejected; no `fMatch`.
    assert_eq!(get_time_offset(), 0);
    assert!(misc_warning().is_some());

    reset_time_for_testing();
}

#[test]
fn original_abs64() {
    assert_eq!(abs64(0), 0);
    assert_eq!(abs64(5), 5);
    assert_eq!(abs64(-5), 5);
    assert_eq!(abs64(35 * 60 - 1), 35 * 60 - 1);
}
