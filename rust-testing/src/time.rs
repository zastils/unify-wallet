//! Original Unify time (`GetTime`, `SetMockTime`, `GetTimeOffset`,
//! `GetAdjustedTime`, `AddTimeData`, `CMedianFilter`). Testing only; no network
//! peers / UI warning / `fDebug` output. Original `nMockTime`, `nTimeOffset`,
//! `vTimeOffsets`, `setKnown`, `fDone`, `nOffsetSample`, `nMedian`, `nSorted`,
//! `nMatch`, `nRequired`. Unify 35-minute adjustment cap; 5-minute matching
//! window. Original sources remain unmodified.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Original `CMedianFilter<int64>` with `nSize`, `vValues`, `vSorted`.
#[derive(Clone, Debug)]
pub struct MedianFilter {
    v_values: Vec<i64>,
    v_sorted: Vec<i64>,
    n_size: usize,
}

impl MedianFilter {
    /// Original `CMedianFilter(size, initial_value)`. Constructor inserts
    /// `initial_value`, reserves `nSize`, copies + sorts `vSorted`.
    pub fn new(n_size: usize, initial_value: i64) -> Self {
        let v_values = vec![initial_value];
        let mut v_sorted = v_values.clone();
        v_sorted.sort();
        Self {
            v_values,
            v_sorted,
            n_size,
        }
    }

    /// Original `CMedianFilter::input`. FIFO `vValues`, rebuild + sort
    /// `vSorted`, drop oldest when `vValues.size()==nSize`.
    pub fn input(&mut self, value: i64) {
        if self.v_values.len() == self.n_size {
            self.v_values.remove(0);
        }
        self.v_values.push(value);
        self.v_sorted = self.v_values.clone();
        self.v_sorted.sort();
    }

    /// Original `CMedianFilter::median`. Odd size `vSorted[size/2]`; even size
    /// `(vSorted[size/2-1]+vSorted[size/2])/2`, integer division.
    pub fn median(&self) -> i64 {
        let size = self.v_sorted.len();
        assert!(size > 0);
        if size & 1 == 1 {
            self.v_sorted[size / 2]
        } else {
            (self.v_sorted[size / 2 - 1] + self.v_sorted[size / 2]) / 2
        }
    }

    /// Original `CMedianFilter::size`, current `vValues`, not `nSize`.
    pub fn size(&self) -> usize {
        self.v_values.len()
    }

    /// Original `CMedianFilter::sorted`, `vSorted`.
    pub fn sorted(&self) -> Vec<i64> {
        self.v_sorted.clone()
    }
}

#[derive(Debug)]
struct TimeState {
    /// Original `nMockTime`; `0` means use real time.
    n_mock_time: i64,
    /// Original `nTimeOffset`.
    n_time_offset: i64,
    /// Original `vTimeOffsets`, original `CMedianFilter<int64> vTimeOffsets(200,0)`.
    v_time_offsets: MedianFilter,
    /// Original `setKnown`. Testing key `CNetAddr`; string identity.
    set_known: BTreeSet<String>,
    /// Original `fDone`, one-time warning emitted.
    f_done: bool,
    /// Original `strMiscWarning`, testing last warning; no UI output.
    str_misc_warning: Option<String>,
}

impl Default for TimeState {
    fn default() -> Self {
        Self {
            n_mock_time: 0,
            n_time_offset: 0,
            v_time_offsets: MedianFilter::new(200, 0),
            set_known: BTreeSet::new(),
            f_done: false,
            str_misc_warning: None,
        }
    }
}

static TIME_STATE: std::sync::OnceLock<Mutex<TimeState>> = std::sync::OnceLock::new();

fn state() -> std::sync::MutexGuard<'static, TimeState> {
    TIME_STATE
        .get_or_init(|| Mutex::new(TimeState::default()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn with_state<R>(f: impl FnOnce(&mut TimeState) -> R) -> R {
    let mut guard = state();
    f(&mut guard)
}

/// Original `GetTime`. `nMockTime` if nonzero, else `time(NULL)`.
pub fn get_time() -> i64 {
    let mock = with_state(|s| s.n_mock_time);
    if mock != 0 {
        return mock;
    }
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

/// Original `SetMockTime`. `nMockTimeIn`.
pub fn set_mock_time(n_mock_time_in: i64) {
    with_state(|s| s.n_mock_time = n_mock_time_in);
}

/// Original `GetTimeOffset`.
pub fn get_time_offset() -> i64 {
    with_state(|s| s.n_time_offset)
}

/// Original `GetAdjustedTime`. `GetTime()+nTimeOffset`.
pub fn get_adjusted_time() -> i64 {
    get_time() + get_time_offset()
}

/// Original `abs64`. Caller must avoid `i64::MIN`, matching original negation
/// overflow caveat; testing uses bounded samples.
pub fn abs64(n: i64) -> i64 {
    if n >= 0 {
        n
    } else {
        -n
    }
}

/// Original `AddTimeData`. `ip`, `nTime`. Original key `CNetAddr`, value
/// `nOffsetSample=nTime-GetTime`; duplicates per key; `CMedianFilter::input`;
/// `vTimeOffsets.size()>=5 && odd`; `nMedian`; `nSorted`; Unify
/// `abs64(nMedian) < 35 * 60`; `nTimeOffset=nMedian` or `0`; testing `fMatch`
/// `nOffset !=0 && abs64(nOffset)<5*60`; `fDone`; original `strMiscWarning`.
/// No `CNetAddr` network normalization, `uiInterface`, `_`, `fDebug`, `printf`.
pub fn add_time_data(ip: &str, n_time: i64) {
    let n_offset_sample = n_time - get_time();
    let key = ip.to_string();

    let mut s = state();
    if !s.set_known.insert(key) {
        return;
    }
    s.v_time_offsets.input(n_offset_sample);

    let v_time_offsets_size = s.v_time_offsets.size();
    if v_time_offsets_size >= 5 && v_time_offsets_size % 2 == 1 {
        let n_median = s.v_time_offsets.median();
        let v_sorted = s.v_time_offsets.sorted();

        if abs64(n_median) < 35 * 60 {
            s.n_time_offset = n_median;
        } else {
            s.n_time_offset = 0;

            if !s.f_done {
                let mut f_match = false;
                for n_offset in v_sorted {
                    if n_offset != 0 && abs64(n_offset) < 5 * 60 {
                        f_match = true;
                    }
                }
                if !f_match {
                    s.f_done = true;
                    let str_message = "Warning: Please check that your computer's date and time are correct! If your clock is wrong Unify will not work properly.".to_string();
                    s.str_misc_warning = Some(str_message);
                }
            }
        }
    }
}

/// Original global `strMiscWarning` setter (`AbortNode` assigns it).
pub fn set_misc_warning(msg: &str) {
    state().str_misc_warning = Some(msg.to_string());
}

/// Testing accessor for original `strMiscWarning`, no UI output.
pub fn misc_warning() -> Option<String> {
    state().str_misc_warning.clone()
}

/// Testing reset for original globals. Not an original Unify API.
pub fn reset_time_for_testing() {
    let mut s = state();
    *s = TimeState::default();
    // Original `CMedianFilter vTimeOffsets(200,0)`, not empty.
    s.v_time_offsets = MedianFilter::new(200, 0);
}

/// Original `CMedianFilter::input` etc are tested separately; testing setter
/// for original `nTimeOffset`, which original fills through `AddTimeData`.
pub fn set_time_offset_for_testing(offset: i64) {
    with_state(|s| s.n_time_offset = offset);
}
