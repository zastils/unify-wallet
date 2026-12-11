//! Original Unify legacy `CScript` / `EvalScript` / `VerifyScript`.
//! Implemented for differential testing against original Unify test vectors.
//! No consensus integration; not a claim of complete original-chain validation.

use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, ToPrimitive, Zero};
use sha2::Digest;

use crate::hash::{double_sha256, sha256};
use crate::serialize::{Hash32, Writer};
use crate::transaction::{OutPoint, StreamOptions, Transaction, TxOut};

pub const MAX_SCRIPT_ELEMENT_SIZE: usize = 520;
pub const MAX_SCRIPT_SIZE: usize = 10_000;
pub const MAX_OPS_PER_SCRIPT: i32 = 201;
pub const MAX_STACK_SIZE: usize = 1_000;
pub const MAX_PUBKEYS_PER_MULTISIG: i32 = 20;

pub const SIGHASH_ALL: i32 = 1;
pub const SIGHASH_NONE: i32 = 2;
pub const SIGHASH_SINGLE: i32 = 3;
pub const SIGHASH_ANYONECANPAY: i32 = 0x80;

pub const SCRIPT_VERIFY_NONE: u32 = 0;
pub const SCRIPT_VERIFY_P2SH: u32 = 1 << 0;
pub const SCRIPT_VERIFY_STRICTENC: u32 = 1 << 1;
pub const SCRIPT_VERIFY_NOCACHE: u32 = 1 << 2;

// Original opcodetype values.
pub const OP_0: u8 = 0x00;
pub const OP_PUSHDATA1: u8 = 0x4c;
pub const OP_PUSHDATA2: u8 = 0x4d;
pub const OP_PUSHDATA4: u8 = 0x4e;
pub const OP_1NEGATE: u8 = 0x4f;
pub const OP_RESERVED: u8 = 0x50;
pub const OP_1: u8 = 0x51;
pub const OP_2: u8 = 0x52;
pub const OP_3: u8 = 0x53;
pub const OP_4: u8 = 0x54;
pub const OP_5: u8 = 0x55;
pub const OP_6: u8 = 0x56;
pub const OP_7: u8 = 0x57;
pub const OP_8: u8 = 0x58;
pub const OP_9: u8 = 0x59;
pub const OP_10: u8 = 0x5a;
pub const OP_11: u8 = 0x5b;
pub const OP_12: u8 = 0x5c;
pub const OP_13: u8 = 0x5d;
pub const OP_14: u8 = 0x5e;
pub const OP_15: u8 = 0x5f;
pub const OP_16: u8 = 0x60;
pub const OP_NOP: u8 = 0x61;
pub const OP_VER: u8 = 0x62;
pub const OP_IF: u8 = 0x63;
pub const OP_NOTIF: u8 = 0x64;
pub const OP_VERIF: u8 = 0x65;
pub const OP_VERNOTIF: u8 = 0x66;
pub const OP_ELSE: u8 = 0x67;
pub const OP_ENDIF: u8 = 0x68;
pub const OP_VERIFY: u8 = 0x69;
pub const OP_RETURN: u8 = 0x6a;
pub const OP_TOALTSTACK: u8 = 0x6b;
pub const OP_FROMALTSTACK: u8 = 0x6c;
pub const OP_2DROP: u8 = 0x6d;
pub const OP_2DUP: u8 = 0x6e;
pub const OP_3DUP: u8 = 0x6f;
pub const OP_2OVER: u8 = 0x70;
pub const OP_2ROT: u8 = 0x71;
pub const OP_2SWAP: u8 = 0x72;
pub const OP_IFDUP: u8 = 0x73;
pub const OP_DEPTH: u8 = 0x74;
pub const OP_DROP: u8 = 0x75;
pub const OP_DUP: u8 = 0x76;
pub const OP_NIP: u8 = 0x77;
pub const OP_OVER: u8 = 0x78;
pub const OP_PICK: u8 = 0x79;
pub const OP_ROLL: u8 = 0x7a;
pub const OP_ROT: u8 = 0x7b;
pub const OP_SWAP: u8 = 0x7c;
pub const OP_TUCK: u8 = 0x7d;
pub const OP_CAT: u8 = 0x7e;
pub const OP_SUBSTR: u8 = 0x7f;
pub const OP_LEFT: u8 = 0x80;
pub const OP_RIGHT: u8 = 0x81;
pub const OP_SIZE: u8 = 0x82;
pub const OP_INVERT: u8 = 0x83;
pub const OP_AND: u8 = 0x84;
pub const OP_OR: u8 = 0x85;
pub const OP_XOR: u8 = 0x86;
pub const OP_EQUAL: u8 = 0x87;
pub const OP_EQUALVERIFY: u8 = 0x88;
pub const OP_RESERVED1: u8 = 0x89;
pub const OP_RESERVED2: u8 = 0x8a;
pub const OP_1ADD: u8 = 0x8b;
pub const OP_1SUB: u8 = 0x8c;
pub const OP_2MUL: u8 = 0x8d;
pub const OP_2DIV: u8 = 0x8e;
pub const OP_NEGATE: u8 = 0x8f;
pub const OP_ABS: u8 = 0x90;
pub const OP_NOT: u8 = 0x91;
pub const OP_0NOTEQUAL: u8 = 0x92;
pub const OP_ADD: u8 = 0x93;
pub const OP_SUB: u8 = 0x94;
pub const OP_MUL: u8 = 0x95;
pub const OP_DIV: u8 = 0x96;
pub const OP_MOD: u8 = 0x97;
pub const OP_LSHIFT: u8 = 0x98;
pub const OP_RSHIFT: u8 = 0x99;
pub const OP_BOOLAND: u8 = 0x9a;
pub const OP_BOOLOR: u8 = 0x9b;
pub const OP_NUMEQUAL: u8 = 0x9c;
pub const OP_NUMEQUALVERIFY: u8 = 0x9d;
pub const OP_NUMNOTEQUAL: u8 = 0x9e;
pub const OP_LESSTHAN: u8 = 0x9f;
pub const OP_GREATERTHAN: u8 = 0xa0;
pub const OP_LESSTHANOREQUAL: u8 = 0xa1;
pub const OP_GREATERTHANOREQUAL: u8 = 0xa2;
pub const OP_MIN: u8 = 0xa3;
pub const OP_MAX: u8 = 0xa4;
pub const OP_WITHIN: u8 = 0xa5;
pub const OP_RIPEMD160: u8 = 0xa6;
pub const OP_SHA1: u8 = 0xa7;
pub const OP_SHA256: u8 = 0xa8;
pub const OP_HASH160: u8 = 0xa9;
pub const OP_HASH256: u8 = 0xaa;
pub const OP_CODESEPARATOR: u8 = 0xab;
pub const OP_CHECKSIG: u8 = 0xac;
pub const OP_CHECKSIGVERIFY: u8 = 0xad;
pub const OP_CHECKMULTISIG: u8 = 0xae;
pub const OP_CHECKMULTISIGVERIFY: u8 = 0xaf;
pub const OP_NOP1: u8 = 0xb0;
pub const OP_NOP2: u8 = 0xb1;
pub const OP_NOP3: u8 = 0xb2;
pub const OP_NOP4: u8 = 0xb3;
pub const OP_NOP5: u8 = 0xb4;
pub const OP_NOP6: u8 = 0xb5;
pub const OP_NOP7: u8 = 0xb6;
pub const OP_NOP8: u8 = 0xb7;
pub const OP_NOP9: u8 = 0xb8;
pub const OP_NOP10: u8 = 0xb9;
pub const OP_INVALIDOPCODE: u8 = 0xff;

pub type Script = Vec<u8>;
pub type Stack = Vec<Vec<u8>>;

fn vch_false() -> Vec<u8> {
    Vec::new()
}
fn vch_true() -> Vec<u8> {
    vec![1]
}

pub fn cast_to_bool(vch: &[u8]) -> bool {
    for (i, b) in vch.iter().enumerate() {
        if *b != 0 {
            // Original negative-zero check.
            if i == vch.len() - 1 && *b == 0x80 {
                return false;
            }
            return true;
        }
    }
    false
}

fn big_zero() -> BigInt {
    BigInt::zero()
}
fn big_one() -> BigInt {
    BigInt::one()
}

/// Original `CBigNum` script-number format: little-endian magnitude, sign bit
/// `0x80` on final byte. Empty vector is zero. Input length is checked by caller.
pub fn script_num_from_bytes(vch: &[u8]) -> BigInt {
    if vch.is_empty() {
        return big_zero();
    }
    let mut magnitude = vch.to_vec();
    let last_index = magnitude.len() - 1;
    let negative = magnitude[last_index] & 0x80 != 0;
    magnitude[last_index] &= 0x7f;

    let big_endian: Vec<u8> = magnitude.iter().rev().copied().collect();
    let value = BigInt::from_bytes_be(Sign::Plus, &big_endian);
    if negative && !value.is_zero() {
        -value
    } else {
        value
    }
}

pub fn script_num_to_bytes(value: &BigInt) -> Vec<u8> {
    if value.is_zero() {
        return Vec::new();
    }
    let negative = value.sign() == Sign::Minus;
    let (_, mut out) = value.abs().to_bytes_le();
    if let Some(last) = out.last_mut() {
        if *last & 0x80 != 0 {
            out.push(if negative { 0x80 } else { 0x00 });
        } else if negative {
            *last |= 0x80;
        }
    }
    out
}

pub fn cast_to_big_num(vch: &[u8]) -> Result<BigInt, ScriptError> {
    if vch.len() > 4 {
        return Err(ScriptError::Overflow);
    }
    Ok(script_num_from_bytes(vch))
}

pub fn cast_to_big_num_saturating(vch: &[u8]) -> Result<BigInt, ScriptError> {
    // Original `CBigNum::getint`, used by OP_PICK/ROLL/CHECKMULTISIG, checks
    // `CastToBigNum` first; then saturates conversion to int.
    let value = cast_to_big_num(vch)?;
    Ok(BigInt::from(big_num_get_int(&value)))
}

pub fn big_num_get_int(value: &BigInt) -> i32 {
    let negative = value.sign() == Sign::Minus;
    let magnitude = value.abs().to_u32().unwrap_or(u32::MAX);
    if negative {
        if magnitude > i32::MAX as u32 {
            i32::MIN
        } else {
            -(magnitude as i32)
        }
    } else if magnitude > i32::MAX as u32 {
        i32::MAX
    } else {
        magnitude as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptError {
    UnexpectedEnd,
    Overflow,
    DisabledOpcode,
    InvalidOpcode,
}

/// Original `CScript::GetOp2`. On invalid/truncated input, `pc` may have
/// advanced before returning `false`, just as original returns false.
pub fn get_op(script: &[u8], pc: &mut usize) -> bool {
    get_op_with_payload(script, pc, None)
}

pub fn get_op_with_payload(script: &[u8], pc: &mut usize, pvch_ret: Option<&mut Vec<u8>>) -> bool {
    if let Some(ret) = pvch_ret.as_ref() {
        let _ = ret;
    }
    let mut output = Vec::new();
    let result = read_op(script, pc, &mut output);
    if let Some(ret) = pvch_ret {
        *ret = output;
    }
    result
}

fn read_op(script: &[u8], pc: &mut usize, output: &mut Vec<u8>) -> bool {
    output.clear();
    if *pc >= script.len() {
        return false;
    }
    let opcode = script[*pc];
    *pc += 1;

    if opcode <= OP_PUSHDATA4 {
        let mut n_size = 0usize;
        if opcode < OP_PUSHDATA1 {
            n_size = opcode as usize;
        } else if opcode == OP_PUSHDATA1 {
            if script.len() - *pc < 1 {
                return false;
            }
            n_size = script[*pc] as usize;
            *pc += 1;
        } else if opcode == OP_PUSHDATA2 {
            if script.len() - *pc < 2 {
                return false;
            }
            n_size = u16::from_le_bytes(script[*pc..*pc + 2].try_into().unwrap()) as usize;
            *pc += 2;
        } else if opcode == OP_PUSHDATA4 {
            if script.len() - *pc < 4 {
                return false;
            }
            n_size = u32::from_le_bytes(script[*pc..*pc + 4].try_into().unwrap()) as usize;
            *pc += 4;
        }
        if script.len() - *pc < n_size {
            return false;
        }
        output.extend_from_slice(&script[*pc..*pc + n_size]);
        *pc += n_size;
    }
    true
}

pub fn read_op_with_opcode(script: &[u8], pc: &mut usize) -> Option<(u8, Vec<u8>, usize)> {
    let mut output = Vec::new();
    if *pc >= script.len() {
        return None;
    }
    let start = *pc;
    let opcode = script[*pc];
    let mut local = *pc;
    let ok = read_op(script, &mut local, &mut output);
    let next = local;
    *pc = next;
    if ok {
        Some((opcode, output, next))
    } else {
        *pc = start;
        None
    }
}

/// Original `CScript::FindAndDelete`, scanning at opcode boundaries.
pub fn find_and_delete(script: &mut Script, pattern: &[u8]) {
    if pattern.is_empty() {
        return;
    }
    let mut pc = 0usize;
    loop {
        while script.len().saturating_sub(pc) >= pattern.len()
            && script[pc..pc + pattern.len()] == pattern[..]
        {
            script.drain(pc..pc + pattern.len());
        }
        if !get_op(script, &mut pc) {
            break;
        }
    }
}

pub fn find_and_delete_pushed(script: &mut Script, value: &[u8]) {
    find_and_delete(script, &push_bytes(value));
}

pub fn find_and_delete_opcode(script: &mut Script, opcode: u8) {
    find_and_delete(script, &[opcode]);
}

pub fn push_bytes(value: &[u8]) -> Script {
    let mut out = Script::new();
    if value.len() < OP_PUSHDATA1 as usize {
        out.push(value.len() as u8);
    } else if value.len() <= 0xff {
        out.push(OP_PUSHDATA1);
        out.push(value.len() as u8);
    } else if value.len() <= 0xffff {
        out.push(OP_PUSHDATA2);
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
    } else {
        out.push(OP_PUSHDATA4);
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    }
    out.extend_from_slice(value);
    out
}

pub fn push_int64(n: i64) -> Script {
    if n == -1 {
        return vec![OP_1NEGATE];
    }
    if n == 0 {
        return vec![OP_0];
    }
    if (1..=16).contains(&n) {
        return vec![OP_1 + (n as u8) - 1];
    }
    let value = BigInt::from(n);
    push_bytes(&script_num_to_bytes(&value))
}

pub fn is_pay_to_script_hash(script_pub_key: &[u8]) -> bool {
    script_pub_key.len() == 23
        && script_pub_key[0] == OP_HASH160
        && script_pub_key[1] == 0x14
        && script_pub_key[22] == OP_EQUAL
}

/// Original `CScript::HasCanonicalPushes`.
pub fn has_canonical_pushes(script: &[u8]) -> bool {
    let mut pc = 0usize;
    while pc < script.len() {
        let opcode = script[pc];
        let mut data = Vec::new();
        if !get_op_with_payload(script, &mut pc, Some(&mut data)) {
            return false;
        }
        if opcode > OP_16 {
            continue;
        }
        if opcode < OP_PUSHDATA1 && opcode > OP_0 && data.len() == 1 && data[0] <= 16 {
            return false;
        }
        if opcode == OP_PUSHDATA1 && data.len() < OP_PUSHDATA1 as usize {
            return false;
        }
        if opcode == OP_PUSHDATA2 && data.len() <= 0xFF {
            return false;
        }
        if opcode == OP_PUSHDATA4 && data.len() <= 0xFFFF {
            return false;
        }
    }
    true
}

/// Original `txnouttype` values recognized by `Solver` in this tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxOutType {
    NonStandard,
    PubKey,
    PubKeyHash,
    ScriptHash,
    MultiSig,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TemplateOp {
    Real(u8),
    PubKey,
    PubKeyHash,
    SmallInteger,
    PubKeys,
}

fn template_op(code: u8) -> TemplateOp {
    TemplateOp::Real(code)
}

/// Original `Solver(scriptPubKey, typeRet, vSolutionsRet)` (the
/// script-pattern overload). P2SH shortcut first, then PUBKEY /
/// PUBKEYHASH / MULTISIG templates in enum(map) order. Multisig
/// `m/n` checks fail the whole solve, as original.
pub fn solver(script_pub_key: &[u8]) -> Option<(TxOutType, Vec<Vec<u8>>)> {
    if is_pay_to_script_hash(script_pub_key) {
        return Some((TxOutType::ScriptHash, vec![script_pub_key[2..22].to_vec()]));
    }
    let templates: [(TxOutType, &[TemplateOp]); 3] = [
        (
            TxOutType::PubKey,
            &[TemplateOp::PubKey, template_op(OP_CHECKSIG)],
        ),
        (
            TxOutType::PubKeyHash,
            &[
                template_op(OP_DUP),
                template_op(OP_HASH160),
                TemplateOp::PubKeyHash,
                template_op(OP_EQUALVERIFY),
                template_op(OP_CHECKSIG),
            ],
        ),
        (
            TxOutType::MultiSig,
            &[
                TemplateOp::SmallInteger,
                TemplateOp::PubKeys,
                TemplateOp::SmallInteger,
                template_op(OP_CHECKMULTISIG),
            ],
        ),
    ];

    let next_op = |script: &[u8], pc: &mut usize| -> Option<(u8, Vec<u8>)> {
        if *pc >= script.len() {
            return None;
        }
        let opcode = script[*pc];
        let mut data = Vec::new();
        if !get_op_with_payload(script, pc, Some(&mut data)) {
            return None;
        }
        Some((opcode, data))
    };

    for (tx_type, template) in templates {
        let mut solutions: Vec<Vec<u8>> = Vec::new();
        let mut pc1 = 0usize;
        let mut pc2 = 0usize;
        let mut matched = false;
        loop {
            if pc1 >= script_pub_key.len() && pc2 >= template.len() {
                if tx_type == TxOutType::MultiSig {
                    if solutions.len() < 2 {
                        return None;
                    }
                    let m = solutions
                        .first()
                        .and_then(|v| v.first())
                        .copied()
                        .unwrap_or(0);
                    let n = solutions
                        .last()
                        .and_then(|v| v.first())
                        .copied()
                        .unwrap_or(0);
                    if m < 1 || n < 1 || m > n || solutions.len() - 2 != n as usize {
                        return None;
                    }
                }
                matched = true;
                break;
            }
            let Some((mut opcode1, mut vch1)) = next_op(script_pub_key, &mut pc1) else {
                break;
            };
            if pc2 >= template.len() {
                break;
            }
            let mut opcode2 = template[pc2];
            pc2 += 1;

            if opcode2 == TemplateOp::PubKeys {
                while (33..=120).contains(&vch1.len()) {
                    solutions.push(vch1.clone());
                    match next_op(script_pub_key, &mut pc1) {
                        Some((op, data)) => {
                            opcode1 = op;
                            vch1 = data;
                        }
                        None => break,
                    }
                }
                if pc2 >= template.len() {
                    break;
                }
                opcode2 = template[pc2];
                pc2 += 1;
            }

            match opcode2 {
                TemplateOp::PubKey => {
                    if !(33..=120).contains(&vch1.len()) {
                        break;
                    }
                    solutions.push(vch1);
                }
                TemplateOp::PubKeyHash => {
                    if vch1.len() != 20 {
                        break;
                    }
                    solutions.push(vch1);
                }
                TemplateOp::SmallInteger => {
                    if opcode1 == OP_0 {
                        solutions.push(vec![0]);
                    } else if (OP_1..=OP_16).contains(&opcode1) {
                        solutions.push(vec![opcode1 - OP_1 + 1]);
                    } else {
                        break;
                    }
                }
                TemplateOp::Real(expected) => {
                    if opcode1 != expected || !vch1.is_empty() {
                        break;
                    }
                }
                TemplateOp::PubKeys => break,
            }
        }
        if matched {
            return Some((tx_type, solutions));
        }
    }
    None
}

/// Original `ScriptSigArgsExpected`.
pub fn script_sig_args_expected(tx_type: TxOutType, solutions: &[Vec<u8>]) -> i32 {
    match tx_type {
        TxOutType::NonStandard => -1,
        TxOutType::PubKey => 1,
        TxOutType::PubKeyHash => 2,
        TxOutType::MultiSig => {
            if solutions.is_empty() || solutions[0].is_empty() {
                return -1;
            }
            solutions[0][0] as i32 + 1
        }
        TxOutType::ScriptHash => 1,
    }
}

/// Original `IsStandard(scriptPubKey)`: `Solver` succeeds.
pub fn is_standard_script(script_pub_key: &[u8]) -> bool {
    solver(script_pub_key).is_some()
}

pub fn is_push_only(script_sig: &[u8]) -> bool {
    let mut pc = 0usize;
    while pc < script_sig.len() {
        let start = pc;
        let opcode = script_sig[pc];
        if !get_op(script_sig, &mut pc) {
            return false;
        }
        if opcode > OP_16 {
            return false;
        }
        let _ = start;
    }
    true
}

/// Testing equivalent of original `SignSignature` for a P2PKH input:
/// `SignatureHash(scriptPubKey, tx, nIn, SIGHASH_ALL)`, sign with the
/// injected secret key, append the `SIGHASH_ALL` byte, and set
/// `scriptSig = push(sig) push(pubkey)`. Invalid secret / out-of-range
/// `n_in` return false without mutating the transaction.
pub fn sign_signature_p2pkh(
    tx_to: &mut Transaction,
    n_in: u32,
    script_pub_key: &[u8],
    secret_key_bytes: &[u8],
) -> bool {
    if n_in as usize >= tx_to.vin.len() {
        return false;
    }
    let Ok(secret) = secp256k1::SecretKey::from_slice(secret_key_bytes) else {
        return false;
    };
    let secp = secp256k1::Secp256k1::new();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let digest = signature_hash(script_pub_key.to_vec(), tx_to, n_in, SIGHASH_ALL);
    let message = secp256k1::Message::from_digest(digest.0);
    let mut sig = secp.sign_ecdsa(&message, &secret).serialize_der().to_vec();
    sig.push(SIGHASH_ALL as u8);
    let mut script_sig = push_bytes(&sig);
    script_sig.extend(push_bytes(&public.serialize()));
    tx_to.vin[n_in as usize].script_sig = script_sig;
    true
}

/// Testing equivalent of original `SignSignature`+`SignN` for P2SH
/// multisig: `scriptSig = OP_0 <sig...> <redeemScript>`, signing
/// `SignatureHash(redeemScript, tx, nIn, SIGHASH_ALL)` with each provided
/// secret whose pubkey appears (in redeem pubkey order) until `m`
/// signatures are collected. Fails (without mutating) on bad input,
/// non-multisig redeem script, insufficient keys, or failed final
/// `VerifyScript(..., SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC)`.
pub fn sign_signature_multisig_p2sh(
    tx_to: &mut Transaction,
    n_in: u32,
    redeem_script: &[u8],
    secret_key_bytes_list: &[&[u8]],
) -> bool {
    if n_in as usize >= tx_to.vin.len() {
        return false;
    }
    let Some((TxOutType::MultiSig, solutions)) = solver(redeem_script) else {
        return false;
    };
    if solutions.len() < 2 || solutions[0].is_empty() {
        return false;
    }
    let m_required = solutions[0][0] as usize;
    let pubkeys = &solutions[1..solutions.len() - 1];

    let secp = secp256k1::Secp256k1::new();
    let digest = signature_hash(redeem_script.to_vec(), tx_to, n_in, SIGHASH_ALL);
    let message = secp256k1::Message::from_digest(digest.0);
    let mut sigs: Vec<Vec<u8>> = Vec::new();
    for pubkey in pubkeys {
        if sigs.len() >= m_required {
            break;
        }
        for secret_bytes in secret_key_bytes_list {
            let Ok(secret) = secp256k1::SecretKey::from_slice(secret_bytes) else {
                continue;
            };
            let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
            if public.serialize() == pubkey.as_slice() {
                let mut sig = secp.sign_ecdsa(&message, &secret).serialize_der().to_vec();
                sig.push(SIGHASH_ALL as u8);
                sigs.push(sig);
                break;
            }
        }
    }
    if sigs.len() < m_required {
        return false;
    }

    let mut script_sig = vec![OP_0];
    for sig in &sigs {
        script_sig.extend(push_bytes(sig));
    }
    script_sig.extend(push_bytes(redeem_script));

    // Original final test solution against the P2SH scriptPubKey.
    let mut p2sh_script = vec![OP_HASH160, 20];
    {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(redeem_script);
        let mut h = Ripemd160::new();
        h.update(sha);
        p2sh_script.extend_from_slice(&h.finalize());
    }
    p2sh_script.push(OP_EQUAL);
    if !verify_script(
        &script_sig,
        &p2sh_script,
        tx_to,
        n_in,
        SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC,
        0,
    ) {
        return false;
    }
    tx_to.vin[n_in as usize].script_sig = script_sig;
    true
}

/// Original `Solver(keystore, scriptPubKey, hash, nHashType, scriptSigRet,
/// whichTypeRet)` testing equivalent. Returns `(signed, type, scriptSig)`.
/// PUBKEYHASH looks up by `hash160(pubkey)`; MULTISIG keeps partial
/// signatures in `scriptSig` even when `signed` is false (original `SignN`
/// behavior); SCRIPTHASH returns the redeem script whose `hash160` matches
/// (original `GetCScript`). `digest` is the caller-computed SignatureHash.
pub fn produce_signature(
    script_pub_key: &[u8],
    digest: &Hash32,
    n_hash_type: i32,
    secret_key_bytes_list: &[&[u8]],
    redeem_scripts: &[Vec<u8>],
) -> (bool, TxOutType, Vec<u8>) {
    let Some((which_type, solutions)) = solver(script_pub_key) else {
        return (false, TxOutType::NonStandard, Vec::new());
    };
    let sign = |secret_bytes: &[u8]| -> Option<Vec<u8>> {
        let secret = secp256k1::SecretKey::from_slice(secret_bytes).ok()?;
        let secp = secp256k1::Secp256k1::new();
        let message = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&message, &secret).serialize_der().to_vec();
        sig.push(n_hash_type as u8);
        Some(sig)
    };
    let find_secret = |pred: &dyn Fn(&[u8]) -> bool| -> Option<&[u8]> {
        secret_key_bytes_list
            .iter()
            .copied()
            .find(|s| secret_pubkey_bytes(s).is_some_and(|pk| pred(&pk)))
    };
    match which_type {
        TxOutType::PubKey => {
            let Some(secret) = find_secret(&|pk| pk == solutions[0].as_slice()) else {
                return (false, which_type, Vec::new());
            };
            match sign(secret) {
                Some(sig) => (true, which_type, push_bytes(&sig)),
                None => (false, which_type, Vec::new()),
            }
        }
        TxOutType::PubKeyHash => {
            // Sign1 by KeyID = hash160(pubkey); then append pubkey from store.
            let mut found: Option<(Vec<u8>, Vec<u8>)> = None;
            for secret_bytes in secret_key_bytes_list {
                let Some(pubkey) = secret_pubkey_bytes(secret_bytes) else {
                    continue;
                };
                let hash: [u8; 20] = {
                    use ripemd::Ripemd160;
                    use sha2::Digest as _;
                    let sha = sha2::Sha256::digest(&pubkey);
                    let mut h = Ripemd160::new();
                    h.update(sha);
                    h.finalize().into()
                };
                if hash.as_slice() == solutions[0].as_slice() {
                    if let Some(sig) = sign(secret_bytes) {
                        found = Some((sig, pubkey));
                    }
                    break;
                }
            }
            match found {
                Some((sig, pubkey)) => {
                    let mut out = push_bytes(&sig);
                    out.extend(push_bytes(&pubkey));
                    (true, which_type, out)
                }
                None => (false, which_type, Vec::new()),
            }
        }
        TxOutType::ScriptHash => {
            for redeem in redeem_scripts {
                let hash: [u8; 20] = {
                    use ripemd::Ripemd160;
                    use sha2::Digest as _;
                    let sha = sha2::Sha256::digest(redeem);
                    let mut h = Ripemd160::new();
                    h.update(sha);
                    h.finalize().into()
                };
                if hash.as_slice() == solutions[0].as_slice() {
                    return (true, which_type, redeem.clone());
                }
            }
            (false, which_type, Vec::new())
        }
        TxOutType::MultiSig => {
            if solutions.len() < 2 || solutions[0].is_empty() {
                return (false, which_type, vec![OP_0]);
            }
            let n_required = solutions[0][0] as usize;
            let pubkeys = &solutions[1..solutions.len() - 1];
            let mut out = vec![OP_0];
            let mut n_signed = 0usize;
            for pubkey in pubkeys {
                if n_signed >= n_required {
                    break;
                }
                if let Some(secret) = find_secret(&|pk| pk == pubkey.as_slice()) {
                    if let Some(sig) = sign(secret) {
                        out.extend(push_bytes(&sig));
                        n_signed += 1;
                    }
                }
            }
            (n_signed >= n_required, which_type, out)
        }
        TxOutType::NonStandard => (false, which_type, Vec::new()),
    }
}

/// Testing `CBasicKeyStore`/`CWallet` keystore subset: keys by KeyID
/// (`hash160(pubkey)`) and redeem scripts by scriptID (`hash160(script)`).
/// Injected generated secrets only; no wallet file / crypter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestingKeyStore {
    pub secrets_by_key_id: std::collections::BTreeMap<[u8; 20], Vec<u8>>,
    pub pubkeys_by_key_id: std::collections::BTreeMap<[u8; 20], Vec<u8>>,
    pub scripts_by_id: std::collections::BTreeMap<[u8; 20], Vec<u8>>,
}
impl TestingKeyStore {
    pub fn new() -> Self {
        Self::default()
    }
    /// Add a secret key; returns its KeyID.
    pub fn add_key(&mut self, secret_bytes: &[u8]) -> Option<[u8; 20]> {
        let secret = secp256k1::SecretKey::from_slice(secret_bytes).ok()?;
        let secp = secp256k1::Secp256k1::new();
        let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret).serialize();
        let key_id = hash160(&pubkey);
        self.secrets_by_key_id.insert(key_id, secret_bytes.to_vec());
        self.pubkeys_by_key_id.insert(key_id, pubkey.to_vec());
        Some(key_id)
    }
    /// Original `AddKey(CPubKey)` (pubkey-only store entry).
    pub fn add_pubkey(&mut self, pubkey: &[u8]) -> Option<[u8; 20]> {
        secp256k1::PublicKey::from_slice(pubkey).ok()?;
        let key_id = hash160(pubkey);
        self.pubkeys_by_key_id.insert(key_id, pubkey.to_vec());
        Some(key_id)
    }
    pub fn get_pubkey(&self, key_id: &[u8; 20]) -> Option<&Vec<u8>> {
        self.pubkeys_by_key_id.get(key_id)
    }
    pub fn get_key(&self, key_id: &[u8; 20]) -> Option<&Vec<u8>> {
        self.secrets_by_key_id.get(key_id)
    }
    pub fn has_key(&self, key_id: &[u8; 20]) -> bool {
        self.pubkeys_by_key_id.contains_key(key_id)
    }
    /// Original `AddCScript`: scriptID = `hash160(script)`.
    pub fn add_cscript(&mut self, script: &[u8]) -> [u8; 20] {
        let script_id = hash160(script);
        self.scripts_by_id.insert(script_id, script.to_vec());
        script_id
    }
    pub fn get_cscript(&self, script_id: &[u8; 20]) -> Option<&Vec<u8>> {
        self.scripts_by_id.get(script_id)
    }
    /// Original `Solver(keystore, ...)` via [`produce_signature`], with
    /// secrets/scripts sourced from this store.
    pub fn produce_signature(
        &self,
        script_pub_key: &[u8],
        digest: &Hash32,
        n_hash_type: i32,
    ) -> (bool, TxOutType, Vec<u8>) {
        let secrets: Vec<&[u8]> = self
            .secrets_by_key_id
            .values()
            .map(|v| v.as_slice())
            .collect();
        let scripts: Vec<Vec<u8>> = self.scripts_by_id.values().cloned().collect();
        produce_signature(script_pub_key, digest, n_hash_type, &secrets, &scripts)
    }
}

/// Original `CKey::SignCompact`: 65-byte recoverable signature
/// `[27 + recid + (4 if compressed)] + 64-byte compact` over `digest`.
pub fn sign_compact(secret_bytes: &[u8], digest: &Hash32, f_compressed: bool) -> Option<Vec<u8>> {
    let secret = secp256k1::SecretKey::from_slice(secret_bytes).ok()?;
    let secp = secp256k1::Secp256k1::new();
    let message = secp256k1::Message::from_digest(digest.0);
    let sig = secp.sign_ecdsa_recoverable(&message, &secret);
    let (rec_id, compact) = sig.serialize_compact();
    let mut out = Vec::with_capacity(65);
    out.push(27 + rec_id.to_i32() as u8 + if f_compressed { 4 } else { 0 });
    out.extend_from_slice(&compact);
    Some(out)
}

/// Original `CPubKey::RecoverCompact` (+ `GetPubKey` form selection by
/// header bit 2). Returns serialized pubkey (33-byte compressed or 65-byte
/// uncompressed per header). Bad length/header/signature -> `None`.
fn recover_pubkey(digest: &Hash32, vch_sig: &[u8]) -> Option<secp256k1::PublicKey> {
    if vch_sig.len() != 65 {
        return None;
    }
    let header = vch_sig[0] as i32;
    let rec_id = (header - 27) & !4;
    let recovery_id = secp256k1::ecdsa::RecoveryId::from_i32(rec_id).ok()?;
    let sig =
        secp256k1::ecdsa::RecoverableSignature::from_compact(&vch_sig[1..65], recovery_id).ok()?;
    let secp = secp256k1::Secp256k1::verification_only();
    let message = secp256k1::Message::from_digest(digest.0);
    secp.recover_ecdsa(&message, &sig).ok()
}

pub fn recover_compact(digest: &Hash32, vch_sig: &[u8]) -> Option<Vec<u8>> {
    let pubkey = recover_pubkey(digest, vch_sig)?;
    let header = vch_sig[0] as i32;
    // Original: `GetPubKey(*this, (vchSig[0]-27) & 4)` — header 32 (recid 1 +
    // compressed) has bit 2 clear in the raw byte, so mask the difference.
    if (header - 27) & 4 != 0 {
        Some(pubkey.serialize().to_vec())
    } else {
        Some(pubkey.serialize_uncompressed().to_vec())
    }
}

/// Original `CPubKey::VerifyCompact`: recover and compare in the input
/// pubkey's compressedness form.
pub fn verify_compact(pubkey_bytes: &[u8], digest: &Hash32, vch_sig: &[u8]) -> bool {
    if vch_sig.len() != 65 {
        return false;
    }
    let Ok(pubkey) = secp256k1::PublicKey::from_slice(pubkey_bytes) else {
        return false;
    };
    let f_compressed = pubkey_bytes.len() == 33;
    let expected = if f_compressed {
        pubkey.serialize().to_vec()
    } else {
        pubkey.serialize_uncompressed().to_vec()
    };
    // Original `VerifyCompact` serializes recovered key in *this* form,
    // regardless of the sig header bit.
    let Some(recovered) = recover_pubkey(digest, vch_sig) else {
        return false;
    };
    let recovered_bytes = if f_compressed {
        recovered.serialize().to_vec()
    } else {
        recovered.serialize_uncompressed().to_vec()
    };
    recovered_bytes == expected
}

fn sign_digest_with_secret(secret_bytes: &[u8], digest: &Hash32) -> Option<Vec<u8>> {
    let secret = secp256k1::SecretKey::from_slice(secret_bytes).ok()?;
    let secp = secp256k1::Secp256k1::new();
    let message = secp256k1::Message::from_digest(digest.0);
    let mut sig = secp.sign_ecdsa(&message, &secret).serialize_der().to_vec();
    sig.push(SIGHASH_ALL as u8);
    Some(sig)
}

fn secret_pubkey_bytes(secret_bytes: &[u8]) -> Option<Vec<u8>> {
    let secret = secp256k1::SecretKey::from_slice(secret_bytes).ok()?;
    let secp = secp256k1::Secp256k1::new();
    Some(
        secp256k1::PublicKey::from_secret_key(&secp, &secret)
            .serialize()
            .to_vec(),
    )
}

/// Generic testing `SignSignature(keystore, fromPubKey, txTo, nIn)`:
/// dispatch on `Solver(fromPubKey)` — PUBKEY (sig only), PUBKEYHASH
/// (`redeem_script` is required only for SCRIPTHASH prev scripts, where
/// `Solver` yields just the 20-byte hash),
/// (sig+pubkey), MULTISIG direct (`OP_0`+sigs), SCRIPTHASH (recurse into
/// redeem script, append serialized redeem). Final `VerifyScript` test
/// with `SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC`, as original.
/// Secrets are injected; no keystore/wallet modeled.
pub fn sign_signature(
    tx_to: &mut Transaction,
    n_in: u32,
    script_pub_key: &[u8],
    redeem_script: Option<&[u8]>,
    secret_key_bytes_list: &[&[u8]],
) -> bool {
    if n_in as usize >= tx_to.vin.len() {
        return false;
    }
    let Some((which_type, solutions)) = solver(script_pub_key) else {
        return false;
    };
    let digest = signature_hash(script_pub_key.to_vec(), tx_to, n_in, SIGHASH_ALL);
    let mut script_sig: Vec<u8> = Vec::new();

    match which_type {
        TxOutType::PubKey => {
            let mut signed = false;
            for secret_bytes in secret_key_bytes_list {
                if secret_pubkey_bytes(secret_bytes).as_deref() == Some(solutions[0].as_slice()) {
                    if let Some(sig) = sign_digest_with_secret(secret_bytes, &digest) {
                        script_sig = push_bytes(&sig);
                        signed = true;
                    }
                    break;
                }
            }
            if !signed {
                return false;
            }
        }
        TxOutType::PubKeyHash => {
            // Delegate to the P2PKH helper with the matching secret.
            for secret_bytes in secret_key_bytes_list {
                let Some(pubkey) = secret_pubkey_bytes(secret_bytes) else {
                    continue;
                };
                let hash: [u8; 20] = {
                    use ripemd::Ripemd160;
                    use sha2::Digest as _;
                    let sha = sha2::Sha256::digest(&pubkey);
                    let mut h = Ripemd160::new();
                    h.update(sha);
                    h.finalize().into()
                };
                if hash.as_slice() == solutions[0].as_slice() {
                    let done = sign_signature_p2pkh(tx_to, n_in, script_pub_key, secret_bytes);
                    if done {
                        let ss = tx_to.vin[n_in as usize].script_sig.clone();
                        return verify_script(
                            &ss,
                            script_pub_key,
                            tx_to,
                            n_in,
                            SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC,
                            0,
                        );
                    }
                    return done;
                }
            }
            return false;
        }
        TxOutType::MultiSig => {
            if solutions.len() < 2 || solutions[0].is_empty() {
                return false;
            }
            let m_required = solutions[0][0] as usize;
            let pubkeys = &solutions[1..solutions.len() - 1];
            let mut sigs: Vec<Vec<u8>> = Vec::new();
            for pubkey in pubkeys {
                if sigs.len() >= m_required {
                    break;
                }
                for secret_bytes in secret_key_bytes_list {
                    if secret_pubkey_bytes(secret_bytes).as_deref() == Some(pubkey.as_slice()) {
                        if let Some(sig) = sign_digest_with_secret(secret_bytes, &digest) {
                            sigs.push(sig);
                        }
                        break;
                    }
                }
            }
            if sigs.len() < m_required {
                return false;
            }
            script_sig.push(OP_0);
            for sig in &sigs {
                script_sig.extend(push_bytes(sig));
            }
        }
        TxOutType::ScriptHash => {
            // `Solver` P2SH solutions hold the 20-byte hash; original looks
            // the redeem script up by hash in the keystore. Testing caller
            // supplies it via `redeem_script`.
            let Some(redeem) = redeem_script.map(|r| r.to_vec()) else {
                return false;
            };
            let Some((sub_type, sub_solutions)) = solver(&redeem) else {
                return false;
            };
            if sub_type == TxOutType::ScriptHash {
                return false;
            }
            // Build inner scriptSig against redeem script, then append redeem.
            let inner_digest = signature_hash(redeem.clone(), tx_to, n_in, SIGHASH_ALL);
            let mut inner: Vec<u8> = Vec::new();
            match sub_type {
                TxOutType::PubKey => {
                    let mut signed = false;
                    for secret_bytes in secret_key_bytes_list {
                        if secret_pubkey_bytes(secret_bytes).as_deref()
                            == Some(sub_solutions[0].as_slice())
                        {
                            if let Some(sig) = sign_digest_with_secret(secret_bytes, &inner_digest)
                            {
                                inner = push_bytes(&sig);
                                signed = true;
                            }
                            break;
                        }
                    }
                    if !signed {
                        return false;
                    }
                }
                TxOutType::PubKeyHash => {
                    let mut signed = false;
                    for secret_bytes in secret_key_bytes_list {
                        let Some(pubkey) = secret_pubkey_bytes(secret_bytes) else {
                            continue;
                        };
                        let hash: [u8; 20] = {
                            use ripemd::Ripemd160;
                            use sha2::Digest as _;
                            let sha = sha2::Sha256::digest(&pubkey);
                            let mut h = Ripemd160::new();
                            h.update(sha);
                            h.finalize().into()
                        };
                        if hash.as_slice() == sub_solutions[0].as_slice() {
                            if let Some(sig) = sign_digest_with_secret(secret_bytes, &inner_digest)
                            {
                                inner = push_bytes(&sig);
                                inner.extend(push_bytes(&pubkey));
                                signed = true;
                            }
                            break;
                        }
                    }
                    if !signed {
                        return false;
                    }
                }
                TxOutType::MultiSig => {
                    // Delegate whole P2SH-multisig signing (it verifies itself).
                    return sign_signature_multisig_p2sh(
                        tx_to,
                        n_in,
                        &redeem,
                        secret_key_bytes_list,
                    );
                }
                _ => return false,
            }
            inner.extend(push_bytes(&redeem));
            script_sig = inner;
        }
        TxOutType::NonStandard => return false,
    }

    if !verify_script(
        &script_sig,
        script_pub_key,
        tx_to,
        n_in,
        SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC,
        0,
    ) {
        return false;
    }
    tx_to.vin[n_in as usize].script_sig = script_sig;
    true
}

fn push_all(values: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in values {
        out.extend(push_bytes(v));
    }
    out
}

/// Original `CombineMultisig` (static, script.cpp): merge signature sets
/// (non-empty, deduplicated as `std::set`), match each sig to the first
/// pubkey it verifies for (`CheckSig(..., 0, 0)`), emit in pubkey order up
/// to `m`, fill missing with `OP_0`, prefixed with the `OP_0`
/// pop-one-too-many workaround.
pub fn combine_multisig(
    script_pub_key: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    solutions: &[Vec<u8>],
    sigs1: &[Vec<u8>],
    sigs2: &[Vec<u8>],
) -> Vec<u8> {
    let mut all_sigs: std::collections::BTreeSet<Vec<u8>> = std::collections::BTreeSet::new();
    for v in sigs1.iter().chain(sigs2.iter()) {
        if !v.is_empty() {
            all_sigs.insert(v.clone());
        }
    }
    if solutions.len() < 2 || solutions[0].is_empty() {
        return vec![OP_0];
    }
    let n_sigs_required = solutions[0][0] as usize;
    let n_pub_keys = solutions.len() - 2;
    let mut sigs: std::collections::BTreeMap<Vec<u8>, Vec<u8>> = std::collections::BTreeMap::new();
    for sig in &all_sigs {
        for i in 0..n_pub_keys {
            let pubkey = &solutions[i + 1];
            if sigs.contains_key(pubkey) {
                continue;
            }
            if check_sig(
                sig.clone(),
                pubkey,
                &script_pub_key.to_vec(),
                tx_to,
                n_in,
                0,
                0,
            ) {
                sigs.insert(pubkey.clone(), sig.clone());
                break;
            }
        }
    }
    let mut result = vec![OP_0];
    let mut n_sigs_have = 0usize;
    for i in 0..n_pub_keys {
        if n_sigs_have >= n_sigs_required {
            break;
        }
        if let Some(sig) = sigs.get(&solutions[i + 1]) {
            result.extend(push_bytes(sig));
            n_sigs_have += 1;
        }
    }
    result.extend(std::iter::repeat_n(OP_0, n_sigs_required - n_sigs_have));
    result
}

/// Original `CombineSignatures(scriptPubKey, txTo, nIn, txType, vSolutions,
/// sigs1, sigs2)` dispatch on stack vectors.
pub fn combine_signatures_from_stacks(
    script_pub_key: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    tx_type: TxOutType,
    solutions: &[Vec<u8>],
    sigs1: &[Vec<u8>],
    sigs2: &[Vec<u8>],
) -> Vec<u8> {
    match tx_type {
        TxOutType::NonStandard => {
            if sigs1.len() >= sigs2.len() {
                push_all(sigs1)
            } else {
                push_all(sigs2)
            }
        }
        TxOutType::PubKey | TxOutType::PubKeyHash => {
            if sigs1.is_empty() || sigs1[0].is_empty() {
                push_all(sigs2)
            } else {
                push_all(sigs1)
            }
        }
        TxOutType::ScriptHash => {
            if sigs1.is_empty() || sigs1.last().unwrap().is_empty() {
                return push_all(sigs2);
            }
            if sigs2.is_empty() || sigs2.last().unwrap().is_empty() {
                return push_all(sigs1);
            }
            let spk = sigs1.last().unwrap().clone();
            let (sub_type, sub_solutions) =
                solver(&spk).unwrap_or((TxOutType::NonStandard, Vec::new()));
            let mut inner1 = sigs1.to_vec();
            inner1.pop();
            let mut inner2 = sigs2.to_vec();
            inner2.pop();
            let mut result = combine_signatures_from_stacks(
                &spk,
                tx_to,
                n_in,
                sub_type,
                &sub_solutions,
                &inner1,
                &inner2,
            );
            result.extend(push_bytes(&spk));
            result
        }
        TxOutType::MultiSig => {
            combine_multisig(script_pub_key, tx_to, n_in, solutions, sigs1, sigs2)
        }
    }
}

/// Original `CombineSignatures(scriptPubKey, txTo, nIn, scriptSig1, scriptSig2)`:
/// `Solver`, `EvalScript` both scriptSigs (`SCRIPT_VERIFY_STRICTENC`),
/// then dispatch. Eval failure yields empty stack for that side.
pub fn combine_signatures(
    script_pub_key: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    script_sig1: &[u8],
    script_sig2: &[u8],
) -> Vec<u8> {
    let (tx_type, solutions) =
        solver(script_pub_key).unwrap_or((TxOutType::NonStandard, Vec::new()));
    let eval_stack = |script_sig: &[u8]| -> Vec<Vec<u8>> {
        let mut stack: Stack = Vec::new();
        if eval_script(
            &mut stack,
            script_sig,
            tx_to,
            n_in,
            SCRIPT_VERIFY_STRICTENC,
            0,
        ) {
            stack
        } else {
            Vec::new()
        }
    };
    let sigs1 = eval_stack(script_sig1);
    let sigs2 = eval_stack(script_sig2);
    combine_signatures_from_stacks(
        script_pub_key,
        tx_to,
        n_in,
        tx_type,
        &solutions,
        &sigs1,
        &sigs2,
    )
}

pub fn signature_hash(
    mut script_code: Script,
    tx_to: &Transaction,
    n_in: u32,
    n_hash_type: i32,
) -> Hash32 {
    let n_in_usize = n_in as usize;
    if n_in_usize >= tx_to.vin.len() {
        let mut h = [0u8; 32];
        h[0] = 1;
        return Hash32::from_wire_bytes(h);
    }
    let mut tx_tmp = tx_to.clone();
    find_and_delete_opcode(&mut script_code, OP_CODESEPARATOR);

    for input in tx_tmp.vin.iter_mut() {
        input.script_sig.clear();
    }
    tx_tmp.vin[n_in_usize].script_sig = script_code;

    if (n_hash_type & 0x1f) == SIGHASH_NONE {
        tx_tmp.vout.clear();
        for (i, input) in tx_tmp.vin.iter_mut().enumerate() {
            if i != n_in_usize {
                input.sequence = 0;
            }
        }
    } else if (n_hash_type & 0x1f) == SIGHASH_SINGLE {
        let n_out = n_in_usize;
        if n_out >= tx_tmp.vout.len() {
            let mut h = [0u8; 32];
            h[0] = 1;
            return Hash32::from_wire_bytes(h);
        }
        tx_tmp.vout.truncate(n_out + 1);
        for output in tx_tmp.vout.iter_mut().take(n_out) {
            *output = TxOut {
                value: -1,
                script_pub_key: Vec::new(),
            };
        }
        for (i, input) in tx_tmp.vin.iter_mut().enumerate() {
            if i != n_in_usize {
                input.sequence = 0;
            }
        }
    }

    if n_hash_type & SIGHASH_ANYONECANPAY != 0 {
        let input = tx_tmp.vin[n_in_usize].clone();
        tx_tmp.vin = vec![input];
    }

    let mut writer = Writer::new();
    tx_tmp.write_with(&mut writer, StreamOptions::GET_HASH);
    writer.i32(n_hash_type);
    Hash32(double_sha256(&writer.bytes))
}

pub fn is_canonical_pubkey(vch_pub_key: &[u8]) -> bool {
    if vch_pub_key.len() < 33 {
        return false;
    }
    if vch_pub_key[0] == 0x04 {
        vch_pub_key.len() == 65
    } else if vch_pub_key[0] == 0x02 || vch_pub_key[0] == 0x03 {
        vch_pub_key.len() == 33
    } else {
        false
    }
}

pub fn is_canonical_signature(vch_sig: &[u8]) -> bool {
    if vch_sig.len() < 9 || vch_sig.len() > 73 {
        return false;
    }
    let n_hash_type = vch_sig[vch_sig.len() - 1] & !(SIGHASH_ANYONECANPAY as u8);
    if !(SIGHASH_ALL as u8..=SIGHASH_SINGLE as u8).contains(&n_hash_type) {
        return false;
    }
    if vch_sig[0] != 0x30 {
        return false;
    }
    if vch_sig[1] as usize != vch_sig.len() - 3 {
        return false;
    }
    let n_len_r = vch_sig[3] as usize;
    if 5 + n_len_r >= vch_sig.len() {
        return false;
    }
    let n_len_s = vch_sig[5 + n_len_r] as usize;
    if n_len_r + n_len_s + 7 != vch_sig.len() {
        return false;
    }

    let r_pos = 4;
    if vch_sig[r_pos - 2] != 0x02 {
        return false;
    }
    if n_len_r == 0 {
        return false;
    }
    if vch_sig[r_pos] & 0x80 != 0 {
        return false;
    }
    if n_len_r > 1 && vch_sig[r_pos] == 0x00 && vch_sig[r_pos + 1] & 0x80 == 0 {
        return false;
    }

    let s_pos = 6 + n_len_r;
    if vch_sig[s_pos - 2] != 0x02 {
        return false;
    }
    if n_len_s == 0 {
        return false;
    }
    if vch_sig[s_pos] & 0x80 != 0 {
        return false;
    }
    if n_len_s > 1 && vch_sig[s_pos] == 0x00 && vch_sig[s_pos + 1] & 0x80 == 0 {
        return false;
    }
    true
}

pub fn check_sig(
    mut vch_sig: Vec<u8>,
    vch_pub_key: &[u8],
    script_code: &Script,
    tx_to: &Transaction,
    n_in: u32,
    n_hash_type_arg: i32,
    _flags: u32,
) -> bool {
    let secp = secp256k1::Secp256k1::verification_only();
    let public_key = match secp256k1::PublicKey::from_slice(vch_pub_key) {
        Ok(k) => k,
        Err(_) => return false,
    };
    if vch_sig.is_empty() {
        return false;
    }
    let n_hash_type = if n_hash_type_arg == 0 {
        *vch_sig.last().unwrap() as i32
    } else if n_hash_type_arg != *vch_sig.last().unwrap() as i32 {
        return false;
    } else {
        n_hash_type_arg
    };
    vch_sig.pop();

    let sighash = signature_hash(script_code.clone(), tx_to, n_in, n_hash_type);
    let message = secp256k1::Message::from_digest(sighash.0);
    let signature = match secp256k1::ecdsa::Signature::from_der_lax(&vch_sig) {
        Ok(s) => s,
        Err(_) => return false,
    };
    // Original uses OpenSSL ECDSA verification without requiring low-S.
    // libsecp256k1 requires normalized S, so verify original S then normalized S.
    if secp.verify_ecdsa(&message, &signature, &public_key).is_ok() {
        return true;
    }
    let mut normalized = signature;
    normalized.normalize_s();
    secp.verify_ecdsa(&message, &normalized, &public_key)
        .is_ok()
}

fn stack_top(stack: &[Vec<u8>], n: i32) -> Option<&Vec<u8>> {
    let len = stack.len() as i32;
    let index = len + n;
    if index < 0 || index >= len {
        None
    } else {
        stack.get(index as usize)
    }
}

fn stack_top_cloned(stack: &[Vec<u8>], n: i32) -> Result<Vec<u8>, ScriptError> {
    stack_top(stack, n)
        .cloned()
        .ok_or(ScriptError::UnexpectedEnd)
}

fn push_bool(stack: &mut Stack, value: bool) {
    stack.push(if value { vch_true() } else { vch_false() });
}

fn push_num(stack: &mut Stack, value: &BigInt) {
    stack.push(script_num_to_bytes(value));
}

fn hash160(vch: &[u8]) -> [u8; 20] {
    let sha = sha256(vch);
    let mut ripemd = ripemd::Ripemd160::new();
    ripemd.update(sha);
    let digest = ripemd.finalize();
    digest.into()
}

fn sha1_hash(vch: &[u8]) -> [u8; 20] {
    let digest = sha1::Sha1::digest(vch);
    digest.into()
}

pub fn eval_script(
    stack: &mut Stack,
    script: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    flags: u32,
    n_hash_type: i32,
) -> bool {
    eval_script_internal(stack, script, tx_to, n_in, flags, n_hash_type).is_ok()
}

fn eval_script_internal(
    stack: &mut Stack,
    script: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    flags: u32,
    n_hash_type: i32,
) -> Result<(), ScriptError> {
    let mut altstack = Stack::new();
    let mut pc = 0usize;
    let mut pbegincodehash = 0usize;
    let mut vf_exec: Vec<bool> = Vec::new();
    let mut n_op_count: i32 = 0;
    let f_strict_encodings = flags & SCRIPT_VERIFY_STRICTENC != 0;

    if script.len() > MAX_SCRIPT_SIZE {
        return Err(ScriptError::InvalidOpcode);
    }

    while pc < script.len() {
        let f_exec = !vf_exec.iter().any(|v| !*v);
        let mut vch_push_value = Vec::new();

        // Read instruction.
        let opcode_pos = pc;
        let opcode = script[pc];
        pc += 1;
        if opcode <= OP_PUSHDATA4 {
            // Reuse read_op by rewinding one opcode; read_op re-clears output.
            let mut read_pc = opcode_pos;
            let mut pushed = Vec::new();
            if !read_op(script, &mut read_pc, &mut pushed) {
                return Err(ScriptError::UnexpectedEnd);
            }
            pc = read_pc;
            vch_push_value = pushed;
        }
        if vch_push_value.len() > MAX_SCRIPT_ELEMENT_SIZE {
            return Err(ScriptError::Overflow);
        }
        if opcode > OP_16 {
            n_op_count += 1;
            if n_op_count > MAX_OPS_PER_SCRIPT {
                return Err(ScriptError::Overflow);
            }
        }

        let disabled = matches!(
            opcode,
            OP_CAT
                | OP_SUBSTR
                | OP_LEFT
                | OP_RIGHT
                | OP_INVERT
                | OP_AND
                | OP_OR
                | OP_XOR
                | OP_2MUL
                | OP_2DIV
                | OP_MUL
                | OP_DIV
                | OP_MOD
                | OP_LSHIFT
                | OP_RSHIFT
        );
        if disabled {
            return Err(ScriptError::DisabledOpcode);
        }

        let enter_switch = f_exec || (OP_IF..=OP_ENDIF).contains(&opcode);
        if f_exec && opcode <= OP_PUSHDATA4 {
            stack.push(vch_push_value);
        } else if enter_switch {
            match opcode {
                OP_1NEGATE => push_num(stack, &-big_one()),
                OP_1..=OP_16 => {
                    let n = (opcode - (OP_1 - 1)) as i32;
                    push_num(stack, &BigInt::from(n));
                }
                OP_NOP | OP_NOP1 | OP_NOP2 | OP_NOP3 | OP_NOP4 | OP_NOP5 | OP_NOP6 | OP_NOP7
                | OP_NOP8 | OP_NOP9 | OP_NOP10 => {}
                OP_IF | OP_NOTIF => {
                    let mut value = false;
                    if f_exec {
                        if stack.is_empty() {
                            return Err(ScriptError::UnexpectedEnd);
                        }
                        value = cast_to_bool(stack.last().unwrap());
                        if opcode == OP_NOTIF {
                            value = !value;
                        }
                        stack.pop();
                    }
                    vf_exec.push(value);
                }
                OP_ELSE => {
                    let last = vf_exec.last_mut().ok_or(ScriptError::UnexpectedEnd)?;
                    *last = !*last;
                }
                OP_ENDIF => {
                    vf_exec.pop().ok_or(ScriptError::UnexpectedEnd)?;
                }
                OP_VERIFY => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let value = cast_to_bool(stack.last().unwrap());
                    if value {
                        stack.pop();
                    } else {
                        return Err(ScriptError::InvalidOpcode);
                    }
                }
                OP_RETURN => return Err(ScriptError::InvalidOpcode),
                OP_TOALTSTACK => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    altstack.push(stack.pop().unwrap());
                }
                OP_FROMALTSTACK => {
                    if altstack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    stack.push(altstack.pop().unwrap());
                }
                OP_2DROP => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    stack.pop();
                    stack.pop();
                }
                OP_2DUP => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch1 = stack_top_cloned(stack, -2)?;
                    let vch2 = stack_top_cloned(stack, -1)?;
                    stack.push(vch1);
                    stack.push(vch2);
                }
                OP_3DUP => {
                    if stack.len() < 3 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch1 = stack_top_cloned(stack, -3)?;
                    let vch2 = stack_top_cloned(stack, -2)?;
                    let vch3 = stack_top_cloned(stack, -1)?;
                    stack.push(vch1);
                    stack.push(vch2);
                    stack.push(vch3);
                }
                OP_2OVER => {
                    if stack.len() < 4 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch1 = stack_top_cloned(stack, -4)?;
                    let vch2 = stack_top_cloned(stack, -3)?;
                    stack.push(vch1);
                    stack.push(vch2);
                }
                OP_2ROT => {
                    if stack.len() < 6 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch1 = stack_top_cloned(stack, -6)?;
                    let vch2 = stack_top_cloned(stack, -5)?;
                    let len = stack.len();
                    stack.drain(len - 6..len - 4);
                    stack.push(vch1);
                    stack.push(vch2);
                }
                OP_2SWAP => {
                    if stack.len() < 4 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let len = stack.len();
                    stack.swap(len - 4, len - 2);
                    stack.swap(len - 3, len - 1);
                }
                OP_IFDUP => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch = stack.last().unwrap().clone();
                    if cast_to_bool(&vch) {
                        stack.push(vch);
                    }
                }
                OP_DEPTH => push_num(stack, &BigInt::from(stack.len())),
                OP_DROP => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    stack.pop();
                }
                OP_DUP => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch = stack.last().unwrap().clone();
                    stack.push(vch);
                }
                OP_NIP => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let len = stack.len();
                    stack.remove(len - 2);
                }
                OP_OVER => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch = stack_top_cloned(stack, -2)?;
                    stack.push(vch);
                }
                OP_PICK | OP_ROLL => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let n_big = cast_to_big_num(stack.last().unwrap())?;
                    let n = big_num_get_int(&n_big);
                    stack.pop();
                    if n < 0 || n as usize >= stack.len() {
                        return Err(ScriptError::InvalidOpcode);
                    }
                    let len = stack.len();
                    let index = len - n as usize - 1;
                    let vch = stack[index].clone();
                    if opcode == OP_ROLL {
                        stack.remove(index);
                    }
                    stack.push(vch);
                }
                OP_ROT => {
                    if stack.len() < 3 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let len = stack.len();
                    stack.swap(len - 3, len - 2);
                    stack.swap(len - 2, len - 1);
                }
                OP_SWAP => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let len = stack.len();
                    stack.swap(len - 2, len - 1);
                }
                OP_TUCK => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch = stack.last().unwrap().clone();
                    let len = stack.len();
                    stack.insert(len - 2, vch);
                }
                OP_SIZE => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let size = stack.last().unwrap().len();
                    push_num(stack, &BigInt::from(size));
                }
                OP_EQUAL | OP_EQUALVERIFY => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch1 = stack_top_cloned(stack, -2)?;
                    let vch2 = stack_top_cloned(stack, -1)?;
                    let equal = vch1 == vch2;
                    stack.pop();
                    stack.pop();
                    push_bool(stack, equal);
                    if opcode == OP_EQUALVERIFY {
                        if equal {
                            stack.pop();
                        } else {
                            return Err(ScriptError::InvalidOpcode);
                        }
                    }
                }
                OP_1ADD | OP_1SUB | OP_NEGATE | OP_ABS | OP_NOT | OP_0NOTEQUAL => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let mut bn = cast_to_big_num(stack.last().unwrap())?;
                    match opcode {
                        OP_1ADD => bn += big_one(),
                        OP_1SUB => bn -= big_one(),
                        OP_NEGATE => bn = -bn,
                        OP_ABS => {
                            if bn.sign() == Sign::Minus {
                                bn = -bn;
                            }
                        }
                        OP_NOT => bn = if bn.is_zero() { big_one() } else { big_zero() },
                        OP_0NOTEQUAL => bn = if !bn.is_zero() { big_one() } else { big_zero() },
                        _ => {}
                    }
                    stack.pop();
                    push_num(stack, &bn);
                }
                OP_ADD
                | OP_SUB
                | OP_BOOLAND
                | OP_BOOLOR
                | OP_NUMEQUAL
                | OP_NUMEQUALVERIFY
                | OP_NUMNOTEQUAL
                | OP_LESSTHAN
                | OP_GREATERTHAN
                | OP_LESSTHANOREQUAL
                | OP_GREATERTHANOREQUAL
                | OP_MIN
                | OP_MAX => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let bn1 = cast_to_big_num(stack_top(stack, -2).unwrap())?;
                    let bn2 = cast_to_big_num(stack_top(stack, -1).unwrap())?;
                    let bn = match opcode {
                        OP_ADD => bn1.clone() + bn2.clone(),
                        OP_SUB => bn1.clone() - bn2.clone(),
                        OP_BOOLAND => bool_big(!bn1.is_zero() && !bn2.is_zero()),
                        OP_BOOLOR => bool_big(!bn1.is_zero() || !bn2.is_zero()),
                        OP_NUMEQUAL | OP_NUMEQUALVERIFY => bool_big(bn1 == bn2),
                        OP_NUMNOTEQUAL => bool_big(bn1 != bn2),
                        OP_LESSTHAN => bool_big(bn1 < bn2),
                        OP_GREATERTHAN => bool_big(bn1 > bn2),
                        OP_LESSTHANOREQUAL => bool_big(bn1 <= bn2),
                        OP_GREATERTHANOREQUAL => bool_big(bn1 >= bn2),
                        OP_MIN => {
                            if bn1 < bn2 {
                                bn1.clone()
                            } else {
                                bn2.clone()
                            }
                        }
                        OP_MAX => {
                            if bn1 > bn2 {
                                bn1.clone()
                            } else {
                                bn2.clone()
                            }
                        }
                        _ => big_zero(),
                    };
                    stack.pop();
                    stack.pop();
                    push_num(stack, &bn);
                    if opcode == OP_NUMEQUALVERIFY {
                        if cast_to_bool(stack.last().unwrap()) {
                            stack.pop();
                        } else {
                            return Err(ScriptError::InvalidOpcode);
                        }
                    }
                }
                OP_WITHIN => {
                    if stack.len() < 3 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let bn1 = cast_to_big_num(stack_top(stack, -3).unwrap())?;
                    let bn2 = cast_to_big_num(stack_top(stack, -2).unwrap())?;
                    let bn3 = cast_to_big_num(stack_top(stack, -1).unwrap())?;
                    let value = bn2 <= bn1 && bn1 < bn3;
                    stack.pop();
                    stack.pop();
                    stack.pop();
                    push_bool(stack, value);
                }
                OP_RIPEMD160 | OP_SHA1 | OP_SHA256 | OP_HASH160 | OP_HASH256 => {
                    if stack.is_empty() {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let vch = stack.pop().unwrap();
                    let vch_hash = match opcode {
                        OP_RIPEMD160 => {
                            let mut h = ripemd::Ripemd160::new();
                            h.update(&vch);
                            h.finalize().to_vec()
                        }
                        OP_SHA1 => sha1_hash(&vch).to_vec(),
                        OP_SHA256 => sha256(&vch).to_vec(),
                        OP_HASH160 => hash160(&vch).to_vec(),
                        OP_HASH256 => double_sha256(&vch).to_vec(),
                        _ => Vec::new(),
                    };
                    stack.push(vch_hash);
                }
                OP_CODESEPARATOR => pbegincodehash = pc,
                OP_CHECKSIG | OP_CHECKSIGVERIFY => {
                    if stack.len() < 2 {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let mut vch_sig = stack_top_cloned(stack, -2)?;
                    let vch_pub_key = stack_top_cloned(stack, -1)?;
                    let mut script_code = script[pbegincodehash..].to_vec();
                    let sig_pattern = push_bytes(&vch_sig);
                    find_and_delete(&mut script_code, &sig_pattern);
                    let _ = &mut vch_sig;

                    let strict_ok = !f_strict_encodings
                        || (is_canonical_signature(&vch_sig) && is_canonical_pubkey(&vch_pub_key));
                    let mut success = strict_ok;
                    if success {
                        success = check_sig(
                            vch_sig,
                            &vch_pub_key,
                            &script_code,
                            tx_to,
                            n_in,
                            n_hash_type,
                            flags,
                        );
                    }
                    stack.pop();
                    stack.pop();
                    push_bool(stack, success);
                    if opcode == OP_CHECKSIGVERIFY {
                        if success {
                            stack.pop();
                        } else {
                            return Err(ScriptError::InvalidOpcode);
                        }
                    }
                }
                OP_CHECKMULTISIG | OP_CHECKMULTISIGVERIFY => {
                    let mut i: i32 = 1;
                    if (stack.len() as i32) < i {
                        return Err(ScriptError::UnexpectedEnd);
                    }
                    let n_keys_count = cast_to_big_num(stack_top(stack, -i).unwrap())?;
                    let n_keys_count = big_num_get_int(&n_keys_count);
                    if !(0..=MAX_PUBKEYS_PER_MULTISIG).contains(&n_keys_count) {
                        return Err(ScriptError::InvalidOpcode);
                    }
                    n_op_count += n_keys_count;
                    if n_op_count > MAX_OPS_PER_SCRIPT {
                        return Err(ScriptError::Overflow);
                    }
                    let ikey_start = i + 1;
                    i = ikey_start + n_keys_count;
                    if (stack.len() as i32) < i {
                        return Err(ScriptError::UnexpectedEnd);
                    }

                    let n_sigs_count = cast_to_big_num(stack_top(stack, -i).unwrap())?;
                    let n_sigs_count = big_num_get_int(&n_sigs_count);
                    if n_sigs_count < 0 || n_sigs_count > n_keys_count {
                        return Err(ScriptError::InvalidOpcode);
                    }
                    let isig_start = i + 1;
                    i = isig_start + n_sigs_count;
                    if (stack.len() as i32) < i {
                        return Err(ScriptError::UnexpectedEnd);
                    }

                    let mut script_code = script[pbegincodehash..].to_vec();
                    for k in 0..n_sigs_count {
                        let sig = stack_top_cloned(stack, -isig_start - k)?;
                        find_and_delete(&mut script_code, &push_bytes(&sig));
                    }

                    let mut success = true;
                    let mut isig = isig_start;
                    let mut ikey = ikey_start;
                    let mut n_sigs_remaining = n_sigs_count;
                    let mut n_keys_remaining = n_keys_count;
                    while success && n_sigs_remaining > 0 {
                        let vch_sig = stack_top_cloned(stack, -isig)?;
                        let vch_pub_key = stack_top_cloned(stack, -ikey)?;
                        let strict_ok = !f_strict_encodings
                            || (is_canonical_signature(&vch_sig)
                                && is_canonical_pubkey(&vch_pub_key));
                        let mut ok = strict_ok;
                        if ok {
                            ok = check_sig(
                                vch_sig,
                                &vch_pub_key,
                                &script_code,
                                tx_to,
                                n_in,
                                n_hash_type,
                                flags,
                            );
                        }
                        if ok {
                            isig += 1;
                            n_sigs_remaining -= 1;
                        }
                        ikey += 1;
                        n_keys_remaining -= 1;
                        if n_sigs_remaining > n_keys_remaining {
                            success = false;
                        }
                    }

                    while i > 0 {
                        stack.pop();
                        i -= 1;
                    }
                    push_bool(stack, success);
                    if opcode == OP_CHECKMULTISIGVERIFY {
                        if success {
                            stack.pop();
                        } else {
                            return Err(ScriptError::InvalidOpcode);
                        }
                    }
                }
                _ => return Err(ScriptError::InvalidOpcode),
            }
        }

        if stack.len() + altstack.len() > MAX_STACK_SIZE {
            return Err(ScriptError::Overflow);
        }
    }

    if !vf_exec.is_empty() {
        return Err(ScriptError::UnexpectedEnd);
    }
    Ok(())
}

fn bool_big(value: bool) -> BigInt {
    if value {
        big_one()
    } else {
        big_zero()
    }
}

pub fn verify_script(
    script_sig: &[u8],
    script_pub_key: &[u8],
    tx_to: &Transaction,
    n_in: u32,
    flags: u32,
    n_hash_type: i32,
) -> bool {
    let mut stack = Stack::new();
    if !eval_script(&mut stack, script_sig, tx_to, n_in, flags, n_hash_type) {
        return false;
    }
    let stack_copy = if flags & SCRIPT_VERIFY_P2SH != 0 {
        stack.clone()
    } else {
        Vec::new()
    };
    if !eval_script(&mut stack, script_pub_key, tx_to, n_in, flags, n_hash_type) {
        return false;
    }
    if stack.is_empty() || !cast_to_bool(stack.last().unwrap()) {
        return false;
    }

    if flags & SCRIPT_VERIFY_P2SH != 0 && is_pay_to_script_hash(script_pub_key) {
        if !is_push_only(script_sig) {
            return false;
        }
        let mut stack_copy = stack_copy;
        let pubkey_serialized = match stack_copy.last().cloned() {
            Some(v) => v,
            None => return false,
        };
        stack_copy.pop();
        if !eval_script(
            &mut stack_copy,
            &pubkey_serialized,
            tx_to,
            n_in,
            flags,
            n_hash_type,
        ) {
            return false;
        }
        if stack_copy.is_empty() || !cast_to_bool(stack_copy.last().unwrap()) {
            return false;
        }
    }
    true
}

/// Original test-vector `CScript` push construction for byte strings.
pub fn pushed(value: &[u8]) -> Script {
    push_bytes(value)
}

/// Original `CScript(OP_*)`.
pub fn op(opcode: u8) -> Script {
    vec![opcode]
}

/// Original `OutPoint` re-export for test construction.
pub type ScriptOutPoint = OutPoint;
