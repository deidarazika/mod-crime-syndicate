//! v0.3.12: the game's bank account (BuckMe), copied from the Bank Balance Editor mod (same org,
//! GPL-3.0; viper-mods/mod-bank-balance-editor v0.1.4, its `engine` module): the Syndicate Safe pays
//! into the bank instead of the wallet, so the $20,000 wallet cap no longer holds money back.
#![allow(dead_code)]

const MAX_BANK_AMOUNT: i64 = 2_000_000_000;
use core::ptr;
use viper::commands::Args;
use alloc::vec::Vec;
use viper::{Error, Game, Result};

// Currency item definition hash: joaat("CURRENCY_CASH")
pub const CURRENCY_CASH: u32 = 0x7C40_7083;

// Verified CURRENCY_CASH inventory slot hashes (1.0.2.1)
pub const SLOT_BANK_PRIMARY: u32 = 0x545A_A73A;
pub const SLOT_BANK_SECONDARY: u32 = 0x0606_76CB;
pub const SLOT_BANK_ALT: u32 = 0x3CC9_BCDC;
pub const SLOT_BANK_ALT2: u32 = 0x54A4_FBDB;
pub const SLOT_WALLET_CASH: u32 = 0x96F2_DE61;
pub const SLOT_STASH_CASH: u32 = 0xA176_8710;

pub const BANK_SLOTS: [u32; 4] = [
    SLOT_BANK_PRIMARY,
    SLOT_BANK_SECONDARY,
    SLOT_BANK_ALT,
    SLOT_BANK_ALT2,
];

// Entity / Inventory RVAs (game_scarlett_master.exe 1.0.2.1)
const RVA_LOCAL_PLAYER_PED: usize = 0x0AB5_6E38;
const RVA_SCRIPT_HANDLE_TO_ENTITY: usize = 0x0035_0170;
const RVA_INVENTORY_GET: usize = 0x050A_B0D0;
const RVA_INV_SLOT_ITEM_COUNT: usize = 0x00B1_EF00;
const RVA_INV_IS_UNIFIED_CURRENCY: usize = 0x00B7_CB20;
const RVA_SLOT_REGISTRY_FIND: usize = 0x0333_8D40;
const RVA_INV_BEGIN_TXN: usize = 0x02EC_2410;
const RVA_INV_FIND_PLACEMENTS_ADD: usize = 0x008F_8C70;
const RVA_INV_FIND_PLACEMENTS_REMOVE: usize = 0x02EC_22C0;
const RVA_INV_ADD_OP_CTOR: usize = 0x02EB_A520;
const RVA_INV_TXN_ADD: usize = 0x015A_4F20;
const RVA_INV_ADD_OP_DTOR: usize = 0x00BF_E920;
const RVA_INV_TXN_REMOVE: usize = 0x01D8_2990;
const RVA_INV_SUBMIT_TXN: usize = 0x00DA_ABA0;
const RVA_GAME_FREE: usize = 0x04D9_C130;
const RVA_INV_TXN_NONE: usize = 0x0AB3_CD80;
const RVA_ZERO_GUID: usize = 0x0ABB_6900;

// CStatsMgr direct setters & script lock (1.0.2.1)
const RVA_LOCK_ENTER: usize = 0x0000_4B40;
const RVA_LOCK_LEAVE: usize = 0x04D9_DAB0;
const RVA_SCRIPT_LOCK: usize = 0x0AAD_44E0;
const RVA_PARSE_STAT_ID: usize = 0x00CA_35D0;
const RVA_CSTATSMGR_SET_INT: usize = 0x0332_F990;

// Item definition registry (pinned in viper-layout as ITEMDEF_REGISTRY / ITEMDEF_FIND).
const RVA_ITEMDEF_REGISTRY: usize = 0x0ABB_75A0;
const RVA_ITEMDEF_FIND: usize = 0x00B1_ED80;
const ITEMDEF_REC_HASH: usize = 0x08;
const ITEMDEF_REC_LIMITS: usize = 0x40;
const ITEMDEF_REC_LIMIT_COUNT: usize = 0x48;
const ITEMDEF_LIMIT_STRIDE: usize = 0x10;
const ITEMDEF_LIMIT_KEY: usize = 0x08;
/// Location key of the cash wallet's entry in `CURRENCY_CASH`'s limit table.
pub const WALLET_LIMIT_KEY: u32 = 0xF824_8DC6;
/// The game's own wallet cap.
pub const GAME_WALLET_CAP: i64 = 20_000;

// Native hash: VI_GET_SECONDARY_PLAYER_PED
const NATIVE_VI_GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;

const ENTITY_ID_OFFSET: usize = 0x9C;
const ENTITY_ARCHETYPE_OFFSET: usize = 0x20;
const ARCHETYPE_MODEL_HASH_OFFSET: usize = 0x60;
const INV_TXN_OBJECT_OFFSET: usize = 0x198;
const TXN_OP_COUNT_OFFSET: usize = 0x16C;

const ITEM_ADD_REASON: u32 = 0xBC94_03C8;
const ITEM_REMOVE_REASON: u32 = 0x3B8F_078A;

const REMOVE_OP_SIZE: usize = 0x40;
const REMOVE_OP_REASON: usize = 0x10;
const REMOVE_OP_KEY: usize = 0x18;
const REMOVE_OP_COUNT: usize = 0x28;
const REMOVE_OP_HASH: usize = 0x30;

#[inline]
fn plausible(p: usize) -> bool {
    p >= 0x1_0000 && p < 0x0000_7FFF_FFFF_FFFF
}

#[inline]
fn addr(rva: usize) -> usize {
    viper::hooks::game_base().wrapping_add(rva)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Placement {
    key_lo: u64,
    key_hi: u64,
    item_key_lo: u64,
    item_key_hi: u64,
    amount: i64,
    _pad28: u64,
    slot_id: u32,
    _pad34: u32,
}

const _: () = assert!(core::mem::size_of::<Placement>() == 0x38);

impl Placement {
    const ZERO: Self = Self {
        key_lo: 0,
        key_hi: 0,
        item_key_lo: 0,
        item_key_hi: 0,
        amount: 0,
        _pad28: 0,
        slot_id: 0,
        _pad34: 0,
    };
}

#[repr(C, align(16))]
struct PlacementVec {
    capacity: u32,
    count: u32,
    data: *mut Placement,
    inline_buf: [Placement; 4],
}

impl PlacementVec {
    fn new() -> Self {
        Self {
            capacity: 4,
            count: 0,
            data: ptr::null_mut(),
            inline_buf: [Placement::ZERO; 4],
        }
    }

    fn init_inline(&mut self) {
        self.capacity = 4;
        self.count = 0;
        self.data = self.inline_buf.as_mut_ptr();
    }

    unsafe fn cleanup(&mut self) {
        let inline_ptr = self.inline_buf.as_mut_ptr();
        if !self.data.is_null() && self.data != inline_ptr {
            let free_fn: extern "C" fn(*mut Placement) =
                core::mem::transmute(addr(RVA_GAME_FREE));
            free_fn(self.data);
        }
        self.data = inline_ptr;
        self.count = 0;
        self.capacity = 4;
    }
}

// Inventory_AddItemsByHash allocates 552 (0x228) bytes on stack for AddOp (size 0x1E8).
#[repr(C, align(16))]
struct AddOpBuf([u8; 0x240]);

#[repr(C, align(16))]
struct RemoveOpBuf([u8; REMOVE_OP_SIZE]);

#[repr(C, align(16))]
struct Guid16([u8; 16]);

pub struct ProtagonistInv {
    pub label: &'static str,
    pub inv: usize,
}

fn label_for_model_hash(hash: u64) -> &'static str {
    if hash == super::JASON_MODEL.hash() {
        "Jason"
    } else if hash == super::LUCIA_MODEL.hash() {
        "Lucia"
    } else {
        "Player"
    }
}

unsafe fn inventory_for_ped(ped: usize) -> Option<ProtagonistInv> {
    if !plausible(ped) {
        return None;
    }
    let entity_id = ptr::read_unaligned((ped + ENTITY_ID_OFFSET) as *const u32);
    if entity_id == 0 {
        return None;
    }
    let inv_get: extern "C" fn(u32) -> usize = core::mem::transmute(addr(RVA_INVENTORY_GET));
    let inv = inv_get(entity_id);
    if !plausible(inv) {
        return None;
    }
    let arch = ptr::read_unaligned((ped + ENTITY_ARCHETYPE_OFFSET) as *const usize);
    let model_hash = if plausible(arch) {
        ptr::read_unaligned((arch + ARCHETYPE_MODEL_HASH_OFFSET) as *const u64)
    } else {
        0
    };
    Some(ProtagonistInv {
        label: label_for_model_hash(model_hash),
        inv,
    })
}

/// Returns the active player's inventory (Jason or Lucia).
pub fn active_inventory() -> Option<ProtagonistInv> {
    unsafe {
        let ped = ptr::read_unaligned(addr(RVA_LOCAL_PLAYER_PED) as *const usize);
        inventory_for_ped(ped)
    }
}

/// Returns the secondary protagonist's inventory if they are currently spawned in the world.
pub fn secondary_inventory(g: &Game<'_>) -> Option<ProtagonistInv> {
    unsafe {
        let res = g.call_by_hash(NATIVE_VI_GET_SECONDARY_PLAYER_PED, &Args::new(), 2)?;
        let h = res.handle();
        let raw_handle: [u64; 2] = h.0;
        if raw_handle[0] == 0 && raw_handle[1] == 0 {
            return None;
        }
        let to_entity: extern "C" fn(*const [u64; 2]) -> usize =
            core::mem::transmute(addr(RVA_SCRIPT_HANDLE_TO_ENTITY));
        let ped = to_entity(&raw_handle);
        let active_ped = ptr::read_unaligned(addr(RVA_LOCAL_PLAYER_PED) as *const usize);
        if !plausible(ped) || ped == active_ped {
            return None;
        }
        inventory_for_ped(ped)
    }
}

/// Address of the wallet's `i64` cap in the `CURRENCY_CASH` item definition, if the record and
/// its limit table look as expected.
fn wallet_cap_slot() -> Option<usize> {
    unsafe {
        let registry = ptr::read_unaligned(addr(RVA_ITEMDEF_REGISTRY) as *const usize);
        if !plausible(registry) {
            return None;
        }
        let find: extern "C" fn(usize, u32) -> usize = core::mem::transmute(addr(RVA_ITEMDEF_FIND));
        let rec = find(registry, CURRENCY_CASH);
        if !plausible(rec) || ptr::read_unaligned((rec + ITEMDEF_REC_HASH) as *const u32) != CURRENCY_CASH {
            return None;
        }
        let table = ptr::read_unaligned((rec + ITEMDEF_REC_LIMITS) as *const usize);
        let n = ptr::read_unaligned((rec + ITEMDEF_REC_LIMIT_COUNT) as *const u16) as usize;
        if !plausible(table) || n == 0 || n > 256 {
            return None;
        }
        (0..n)
            .map(|i| table + i * ITEMDEF_LIMIT_STRIDE)
            .find(|&e| ptr::read_unaligned((e + ITEMDEF_LIMIT_KEY) as *const u32) == WALLET_LIMIT_KEY)
    }
}

/// v0.3.15: every `(location key, cap)` entry of `CURRENCY_CASH`'s limit table (diagnostics).
pub fn cash_limits() -> Vec<(u32, i64)> {
    let mut out = Vec::new();
    unsafe {
        let registry = ptr::read_unaligned(addr(RVA_ITEMDEF_REGISTRY) as *const usize);
        if !plausible(registry) {
            return out;
        }
        let find: extern "C" fn(usize, u32) -> usize = core::mem::transmute(addr(RVA_ITEMDEF_FIND));
        let rec = find(registry, CURRENCY_CASH);
        if !plausible(rec) || ptr::read_unaligned((rec + ITEMDEF_REC_HASH) as *const u32) != CURRENCY_CASH {
            return out;
        }
        let table = ptr::read_unaligned((rec + ITEMDEF_REC_LIMITS) as *const usize);
        let n = ptr::read_unaligned((rec + ITEMDEF_REC_LIMIT_COUNT) as *const u16) as usize;
        if !plausible(table) || n > 256 {
            return out;
        }
        for i in 0..n {
            let e = table + i * ITEMDEF_LIMIT_STRIDE;
            out.push((ptr::read_unaligned((e + ITEMDEF_LIMIT_KEY) as *const u32), ptr::read_unaligned(e as *const i64)));
        }
    }
    out
}

/// The wallet cap the game applies now (`None` if the item data isn't loaded or doesn't match).
pub fn wallet_cap() -> Option<i64> {
    wallet_cap_slot().map(|e| unsafe { ptr::read_unaligned(e as *const i64) })
}

/// Sets the wallet cap. Refused when the current value is neither the game's 20000 nor one of
/// `ours` (a game version with other data: leave it alone).
pub fn set_wallet_cap(cap: i64, ours: &[i64]) -> Result<i64> {
    let e = wallet_cap_slot().ok_or(Error::NotFound)?;
    unsafe {
        let cur = ptr::read_unaligned(e as *const i64);
        if cur == cap {
            return Ok(cur);
        }
        if cur != GAME_WALLET_CAP && !ours.contains(&cur) {
            viper::log!("crime-syndicate bank: wallet cap entry holds {cur}, not 20000; not touched");
            return Err(Error::Refused("unexpected wallet cap data (other game version?)"));
        }
        ptr::write_unaligned(e as *mut i64, cap);
        Ok(cur)
    }
}

/// Returns `true` when this inventory uses unified currency (`sub_140B7CB20`), where
/// `AccBal` is stored in `SLOT_WALLET_CASH` (`0x96F2_DE61`) and `CashBal` is 0.
pub fn is_unified_currency(inv: usize) -> bool {
    if !plausible(inv) {
        return false;
    }
    unsafe {
        let f: extern "C" fn(usize) -> u8 =
            core::mem::transmute(addr(RVA_INV_IS_UNIFIED_CURRENCY));
        f(inv) != 0
    }
}

/// Reads the `CURRENCY_CASH` balance in a specific inventory slot.
pub fn read_slot_balance(inv: usize, slot_hash: u32) -> i64 {
    if !plausible(inv) {
        return 0;
    }
    unsafe {
        let f: extern "C" fn(usize, u32, u32) -> i64 =
            core::mem::transmute(addr(RVA_INV_SLOT_ITEM_COUNT));
        f(inv, CURRENCY_CASH, slot_hash)
    }
}

/// Total bank account balance across all bank slots (or `SLOT_WALLET_CASH` in unified mode,
/// matching `sub_142ECAD00`).
pub fn read_bank_balance(inv: usize) -> i64 {
    if is_unified_currency(inv) {
        return read_slot_balance(inv, SLOT_WALLET_CASH);
    }
    let mut total: i64 = 0;
    for &slot in &BANK_SLOTS {
        total = total.saturating_add(read_slot_balance(inv, slot));
    }
    total
}

/// Resolves the transaction target object (`*(inv + 0x198)`, falling back to `inv`).
unsafe fn resolve_txn_obj(inv: usize) -> usize {
    let q = ptr::read_unaligned((inv + INV_TXN_OBJECT_OFFSET) as *const usize);
    if plausible(q) { q } else { inv }
}

/// Queues an inventory transaction adding up to `amount` of `CURRENCY_CASH` into `slot_hash`.
/// Returns the actual queued deposit amount on success.
pub fn add_currency_to_slot(inv: usize, slot_hash: u32, amount: i64) -> Result<i64> {
    if amount <= 0 {
        return Err(Error::InvalidArgument("amount must be > 0"));
    }
    if !plausible(inv) {
        return Err(Error::NoInventory);
    }
    unsafe {
        let txn_obj = resolve_txn_obj(inv);
        let unified = is_unified_currency(inv);

        let find_slot: extern "C" fn(u32) -> usize =
            core::mem::transmute(addr(RVA_SLOT_REGISTRY_FIND));
        let slot_ptr = find_slot(slot_hash);
        if !plausible(slot_ptr) {
            viper::log!(
                "crime-syndicate bank: add_currency_to_slot FAILED (slot not found) inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount
            );
            return Err(Error::NotFound);
        }

        let begin_txn: extern "C" fn(usize, u32, u8) -> usize =
            core::mem::transmute(addr(RVA_INV_BEGIN_TXN));
        let mut txn = begin_txn(txn_obj, ITEM_ADD_REASON, 0);
        if !plausible(txn) {
            viper::log!(
                "crime-syndicate bank: add_currency_to_slot FAILED (begin_txn null) inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount
            );
            return Err(Error::Refused("failed to begin inventory transaction"));
        }

        let mut placements = PlacementVec::new();
        placements.init_inline();

        let find_add: extern "C" fn(usize, u32, i64, *mut PlacementVec, usize, usize) -> u8 =
            core::mem::transmute(addr(RVA_INV_FIND_PLACEMENTS_ADD));
        let ok = find_add(txn_obj, CURRENCY_CASH, amount, &mut placements, slot_ptr, 0);

        let p0_summary = if placements.count > 0 && !placements.data.is_null() {
            Some(*placements.data)
        } else {
            None
        };

        let mut queued_amount: i64 = 0;
        let mut txn_add_ok: u32 = 0;

        if ok != 0 && placements.count > 0 && !placements.data.is_null() {
            let add_op_ctor: extern "C" fn(
                *mut u8,
                u32,
                i64,
                *const Placement,
                u32,
                u8,
                u32,
                *const Guid16,
                u64,
                u8,
            ) = core::mem::transmute(addr(RVA_INV_ADD_OP_CTOR));
            let txn_add: extern "C" fn(usize, *mut u8, u8) -> u8 =
                core::mem::transmute(addr(RVA_INV_TXN_ADD));
            let add_op_dtor: extern "C" fn(*mut u8) =
                core::mem::transmute(addr(RVA_INV_ADD_OP_DTOR));

            let zero_guid = Guid16(ptr::read_unaligned(addr(RVA_ZERO_GUID) as *const [u8; 16]));
            let n = placements.count as usize;
            for i in 0..n {
                let p = placements.data.add(i);
                let entry = *p;
                if entry.slot_id == 0
                    || entry.key_lo == 0
                    || entry.key_hi == 0
                    || entry.amount <= 0
                {
                    continue;
                }
                let mut op = AddOpBuf([0u8; 0x240]);
                add_op_ctor(
                    op.0.as_mut_ptr(),
                    CURRENCY_CASH,
                    entry.amount,
                    p,
                    entry.slot_id,
                    0,
                    ITEM_ADD_REASON,
                    &zero_guid,
                    0,
                    1,
                );
                if txn_add(txn, op.0.as_mut_ptr(), 0) != 0 {
                    txn_add_ok += 1;
                    queued_amount = queued_amount.saturating_add(entry.amount);
                }
                add_op_dtor(op.0.as_mut_ptr());
            }
        }

        let op_count = ptr::read_unaligned((txn + TXN_OP_COUNT_OFFSET) as *const u32);
        let none_id = ptr::read_unaligned(addr(RVA_INV_TXN_NONE) as *const u32);
        let mut out_txn_id = none_id;

        if op_count > 0 {
            let submit: extern "C" fn(usize, *mut u32, *mut usize) =
                core::mem::transmute(addr(RVA_INV_SUBMIT_TXN));
            submit(txn_obj, &mut out_txn_id, &mut txn);
        } else {
            let vtbl = ptr::read_unaligned(txn as *const usize);
            if plausible(vtbl) {
                let dtor: extern "C" fn(usize, u32) =
                    core::mem::transmute(ptr::read_unaligned((vtbl + 0x18) as *const usize));
                dtor(txn, 1);
            }
        }

        let p_count = placements.count;
        let p_data = placements.data as usize;
        placements.cleanup();

        if op_count > 0 && out_txn_id != none_id {
            Ok(queued_amount)
        } else {
            if let Some(p0) = p0_summary {
                viper::log!(
                    "crime-syndicate bank: add_currency_to_slot REFUSED inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={} ok={} placements.count={} placements.data=0x{:X} p0=(slot_id=0x{:08X} key={:016X}:{:016X} item={:016X}:{:016X} amt={}) txn_add_ok={} op_count={} out_txn_id=0x{:08X} none_id=0x{:08X}",
                    inv, txn_obj, unified, slot_hash, slot_ptr, amount, ok, p_count, p_data,
                    p0.slot_id, p0.key_lo, p0.key_hi, p0.item_key_lo, p0.item_key_hi, p0.amount,
                    txn_add_ok, op_count, out_txn_id, none_id
                );
            } else {
                viper::log!(
                    "crime-syndicate bank: add_currency_to_slot REFUSED inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={} ok={} placements.count={} placements.data=0x{:X} p0=none txn_add_ok={} op_count={} out_txn_id=0x{:08X} none_id=0x{:08X}",
                    inv, txn_obj, unified, slot_hash, slot_ptr, amount, ok, p_count, p_data,
                    txn_add_ok, op_count, out_txn_id, none_id
                );
            }
            Err(Error::Refused("slot refused currency deposit"))
        }
    }
}

/// v0.3.15: the most BuckMe takes in one deposit. Anything over it became a "pending
/// transaction" from "unknown" that never cleared (tester, 2026-12-12). `CURRENCY_CASH`'s limit
/// table holds 100000 under two location keys (0x3F3827B5, 0xDB7E8E1C) next to the wallet's 20000
/// (`WALLET_LIMIT_KEY`), read live 2026-12-12.
pub const BANK_DEPOSIT_CAP: i64 = 100_000;

/// What one deposit of the `owed` amount puts in the bank: at most [`BANK_DEPOSIT_CAP`].
pub fn capped_deposit(owed: u64) -> i64 {
    owed.min(BANK_DEPOSIT_CAP as u64) as i64
}

/// Deposits up to [`BANK_DEPOSIT_CAP`] of `CURRENCY_CASH` into the protagonist's bank account, in
/// the first verified bank slot that takes it (or `SLOT_WALLET_CASH` when unified currency mode
/// is active). v0.3.15: one slot only, never a remainder spread over the other slots.
pub fn add_currency_to_bank(inv: usize, amount: i64) -> Result<i64> {
    if amount <= 0 {
        return Err(Error::InvalidArgument("amount must be > 0"));
    }
    let amount = amount.min(BANK_DEPOSIT_CAP);
    if is_unified_currency(inv) {
        return add_currency_to_slot(inv, SLOT_WALLET_CASH, amount);
    }
    let mut last_err = Error::Refused("slot refused currency deposit");
    for &slot in &BANK_SLOTS {
        match add_currency_to_slot(inv, slot, amount) {
            Ok(n) if n > 0 => {
                if slot != SLOT_BANK_PRIMARY {
                    viper::log!("crime-syndicate bank: bank deposit went to slot 0x{:08X} (+{})", slot, n);
                }
                return Ok(n);
            }
            Ok(_) => {}
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// Queues an inventory transaction removing up to `amount` of `CURRENCY_CASH` from `slot_hash`.
/// Returns the actual queued withdrawal amount on success.
pub fn remove_currency_from_slot(inv: usize, slot_hash: u32, amount: i64) -> Result<i64> {
    if amount <= 0 {
        return Err(Error::InvalidArgument("amount must be > 0"));
    }
    if !plausible(inv) {
        return Err(Error::NoInventory);
    }
    unsafe {
        let txn_obj = resolve_txn_obj(inv);
        let unified = is_unified_currency(inv);

        let find_slot: extern "C" fn(u32) -> usize =
            core::mem::transmute(addr(RVA_SLOT_REGISTRY_FIND));
        let slot_ptr = find_slot(slot_hash);
        if !plausible(slot_ptr) {
            viper::log!(
                "crime-syndicate bank: remove_currency_from_slot FAILED (slot not found) inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount
            );
            return Err(Error::NotFound);
        }

        let mut placements = PlacementVec::new();
        placements.init_inline();

        let find_rem: extern "C" fn(usize, u32, i64, *mut PlacementVec, usize, usize) -> u8 =
            core::mem::transmute(addr(RVA_INV_FIND_PLACEMENTS_REMOVE));
        let ok = find_rem(txn_obj, CURRENCY_CASH, amount, &mut placements, slot_ptr, 0);
        if ok == 0 || placements.count == 0 || placements.data.is_null() {
            let p_count = placements.count;
            let p_data = placements.data as usize;
            placements.cleanup();
            viper::log!(
                "crime-syndicate bank: remove_currency_from_slot REFUSED (no placements) inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={} ok={} placements.count={} placements.data=0x{:X}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount, ok, p_count, p_data
            );
            return Err(Error::Refused("no currency found in slot to withdraw"));
        }

        let p0 = *placements.data;

        let begin_txn: extern "C" fn(usize, u32, u8) -> usize =
            core::mem::transmute(addr(RVA_INV_BEGIN_TXN));
        let mut txn = begin_txn(txn_obj, ITEM_REMOVE_REASON, 0);
        if !plausible(txn) {
            placements.cleanup();
            viper::log!(
                "crime-syndicate bank: remove_currency_from_slot FAILED (begin_txn null) inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount
            );
            return Err(Error::Refused("failed to begin withdraw transaction"));
        }

        let txn_remove: extern "C" fn(usize, *mut u8, u8) -> u8 =
            core::mem::transmute(addr(RVA_INV_TXN_REMOVE));

        let mut queued_amount: i64 = 0;
        let mut txn_rem_ok: u32 = 0;
        let n = placements.count as usize;
        for i in 0..n {
            let entry = *placements.data.add(i);
            if entry.slot_id == 0
                || entry.key_lo == 0
                || entry.key_hi == 0
                || entry.item_key_lo == 0
                || entry.item_key_hi == 0
                || entry.amount <= 0
            {
                continue;
            }
            let mut op = RemoveOpBuf([0u8; REMOVE_OP_SIZE]);
            let base = op.0.as_mut_ptr();
            ptr::write_unaligned(base.add(REMOVE_OP_REASON) as *mut u32, ITEM_REMOVE_REASON);
            ptr::write_unaligned(
                base.add(REMOVE_OP_KEY) as *mut [u64; 2],
                [entry.item_key_lo, entry.item_key_hi],
            );
            ptr::write_unaligned(base.add(REMOVE_OP_COUNT) as *mut i64, entry.amount);
            ptr::write_unaligned(base.add(REMOVE_OP_HASH) as *mut u32, CURRENCY_CASH);
            if txn_remove(txn, base, 0) != 0 {
                txn_rem_ok += 1;
                queued_amount = queued_amount.saturating_add(entry.amount);
            }
        }

        let op_count = ptr::read_unaligned((txn + TXN_OP_COUNT_OFFSET) as *const u32);
        let none_id = ptr::read_unaligned(addr(RVA_INV_TXN_NONE) as *const u32);
        let mut out_txn_id = none_id;

        if op_count > 0 {
            let submit: extern "C" fn(usize, *mut u32, *mut usize) =
                core::mem::transmute(addr(RVA_INV_SUBMIT_TXN));
            submit(txn_obj, &mut out_txn_id, &mut txn);
        } else {
            let vtbl = ptr::read_unaligned(txn as *const usize);
            if plausible(vtbl) {
                let dtor: extern "C" fn(usize, u32) =
                    core::mem::transmute(ptr::read_unaligned((vtbl + 0x18) as *const usize));
                dtor(txn, 1);
            }
        }

        let p_count = placements.count;
        let p_data = placements.data as usize;
        placements.cleanup();

        if op_count > 0 && out_txn_id != none_id {
            Ok(queued_amount)
        } else {
            viper::log!(
                "crime-syndicate bank: remove_currency_from_slot REFUSED inv=0x{:X} txn_obj=0x{:X} unified={} slot=0x{:08X} slot_ptr=0x{:X} amount={} ok={} placements.count={} placements.data=0x{:X} p0=(slot_id=0x{:08X} key={:016X}:{:016X} item={:016X}:{:016X} amt={}) txn_rem_ok={} op_count={} out_txn_id=0x{:08X} none_id=0x{:08X}",
                inv, txn_obj, unified, slot_hash, slot_ptr, amount, ok, p_count, p_data,
                p0.slot_id, p0.key_lo, p0.key_hi, p0.item_key_lo, p0.item_key_hi, p0.amount,
                txn_rem_ok, op_count, out_txn_id, none_id
            );
            Err(Error::Refused("slot refused currency withdrawal"))
        }
    }
}

/// Takes up to `amount` cash out of the cash wallet slot only (bank and stash slots are never
/// touched). Refused on a unified-currency inventory, where the wallet slot also holds the bank
/// balance.
pub fn take_wallet_cash(inv: usize, amount: i64) -> Result<i64> {
    if is_unified_currency(inv) {
        return Err(Error::Refused("wallet and bank share one balance on this save"));
    }
    let in_wallet = read_slot_balance(inv, SLOT_WALLET_CASH);
    if in_wallet <= 0 {
        return Err(Error::Refused("no cash in the wallet slot"));
    }
    remove_currency_from_slot(inv, SLOT_WALLET_CASH, amount.min(in_wallet))
}

/// Sets `slot_hash` to an exact `target` balance (adding or withdrawing the delta).
pub fn set_slot_balance(inv: usize, slot_hash: u32, target: i64) -> Result<i64> {
    let clamped = target.clamp(0, MAX_BANK_AMOUNT);
    let current = read_slot_balance(inv, slot_hash);
    let delta = clamped - current;
    if delta > 0 {
        let _ = add_currency_to_slot(inv, slot_hash, delta)?;
    } else if delta < 0 {
        let _ = remove_currency_from_slot(inv, slot_hash, -delta)?;
    }
    Ok(clamped)
}

/// Sets a protagonist's total bank balance to `target`.
pub fn set_bank_balance(inv: usize, target: i64) -> Result<i64> {
    let clamped = target.clamp(0, MAX_BANK_AMOUNT);
    if is_unified_currency(inv) {
        return set_slot_balance(inv, SLOT_WALLET_CASH, clamped);
    }
    let current = read_bank_balance(inv);
    let delta = clamped - current;
    if delta > 0 {
        let _ = add_currency_to_bank(inv, delta)?;
    } else if delta < 0 {
        let mut to_remove = -delta;
        for &slot in &BANK_SLOTS {
            if to_remove <= 0 {
                break;
            }
            let bal = read_slot_balance(inv, slot);
            if bal > 0 {
                let take = bal.min(to_remove);
                let removed = remove_currency_from_slot(inv, slot, take)?;
                to_remove = to_remove.saturating_sub(removed);
            }
        }
    }
    Ok(clamped)
}

/// Direct `CStatsMgr::SetInt` write bypassing the script-context gate in `STAT_ID_SET_INT`.
pub fn set_stat_int_direct(g: &Game<'_>, stat: viper::stats::Stat, value: i32) -> Result<()> {
    if !stat.exists(g) {
        return Err(Error::NotFound);
    }
    unsafe {
        let lock_enter: extern "C" fn(usize) = core::mem::transmute(addr(RVA_LOCK_ENTER));
        let lock_leave: extern "C" fn(usize) = core::mem::transmute(addr(RVA_LOCK_LEAVE));
        let parse_stat_id: extern "C" fn(*const [u32; 4], *mut [u32; 3]) =
            core::mem::transmute(addr(RVA_PARSE_STAT_ID));
        let set_int: extern "C" fn(*const [u32; 3], i32, u64) =
            core::mem::transmute(addr(RVA_CSTATSMGR_SET_INT));

        let raw_id: [u32; 4] = [stat.base, stat.item, stat.scope, u32::MAX];
        let mut parsed: [u32; 3] = [0; 3];

        let lock = addr(RVA_SCRIPT_LOCK);
        lock_enter(lock);
        parse_stat_id(&raw_id, &mut parsed);
        set_int(&parsed, value, 1);
        lock_leave(lock);
        Ok(())
    }
}
