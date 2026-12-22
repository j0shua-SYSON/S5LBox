/*
 * S5LBox — ARMv6 interpreter.
 *
 * Scope (M1, in progress): the ARM instruction set (Thumb comes later).
 * Implemented: condition evaluation, the barrel shifter with carry-out,
 * the full data-processing group (AND..MVN) in immediate/register forms with
 * flag setting, branch/branch-with-link, single-data-transfer (LDR/STR, byte
 * and word, pre/post-indexed, writeback), and 32-bit multiply (MUL/MLA).
 *
 * Correctness is the priority for this milestone; the dynarec (see docs) will
 * later reuse this interpreter as its semantic oracle. Everything here is exact
 * ARMv6 behaviour, including r15-reads-as-PC+8 pipeline semantics.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "arm.h"
#include <string.h>
#include "vfp.h"

#include <stddef.h>

/* ------------------------------------------------------------------ helpers */

#if defined(_MSC_VER)
#define ARM_INTERP_NOINLINE __declspec(noinline)
#elif defined(__clang__) || defined(__GNUC__)
#define ARM_INTERP_NOINLINE __attribute__((noinline))
#else
#define ARM_INTERP_NOINLINE
#endif

static inline void set_flag(arm_cpu_t *c, uint32_t bit, bool on) {
    if (on) c->cpsr |= bit; else c->cpsr &= ~bit;
}
static inline bool get_flag(const arm_cpu_t *c, uint32_t bit) {
    return (c->cpsr & bit) != 0;
}

/* Defined below, but needed by the CP15 helper above it. */
static inline uint32_t reg_read(const arm_cpu_t *c, uint32_t pc, unsigned n);

static inline bool cpu_is_priv(const arm_cpu_t *c) {
    return (c->cpsr & ARM_CPSR_MODE_MASK) != ARM_MODE_USR;
}

/*
 * Give an explicitly opted-in platform one chance to consume a privileged
 * SVC as a host service. The architectural CPU state is transactional:
 * HANDLED and REDIRECTED commit callback changes; every other result discards
 * them. ERROR remains distinct so arm_step can stop instead of misreading
 * failed host I/O as an ordinary guest SVC. Platform state reached through
 * the callback context is outside the CPU's control and is covered by the
 * contract in arm.h.
 */
/* arm_cpu_t deliberately carries large translation/data caches.  The saved
 * rollback image below is therefore about 68 KiB in the shipping arm64 build.
 * Apple Clang LTO used to inline this helper into arm_step(), making every
 * ordinary guest instruction call ___chkstk_darwin and reserve that frame even
 * though only an actual privileged SVC can reach the snapshot.  Keep the rare
 * transactional path out of line; its architectural behavior is unchanged. */
static ARM_INTERP_NOINLINE arm_svc_result_t
privileged_svc_result(arm_cpu_t *c, uint32_t pc, uint32_t encoding) {
    if (!cpu_is_priv(c) || c->bus->privileged_svc_handler == NULL)
        return ARM_SVC_UNHANDLED;

    arm_cpu_t saved = *c;
    arm_svc_result_t result =
        c->bus->privileged_svc_handler(c->bus->privileged_svc_ctx,
                                       c, pc, encoding);
    if (arm_bus_access_failed(c->bus)) result = ARM_SVC_ERROR;
    if (result == ARM_SVC_HANDLED || result == ARM_SVC_REDIRECTED)
        return result;

    *c = saved;
    if (result == ARM_SVC_ERROR) {
        /* arm_step counted the SVC before decode, but a failed host service
         * did not retire and the machine will not tick devices after HALT.
         * Unsigned decrement deliberately reverses the increment even when
         * the pre-step count was UINT64_MAX and that increment wrapped to 0. */
        c->cycles--;
        return ARM_SVC_ERROR;
    }
    return ARM_SVC_UNHANDLED;
}

#undef ARM_INTERP_NOINLINE

/*
 * Data-side memory accessors. Every guest load/store goes through translation;
 * a fault is latched on the CPU and converted into a data abort by arm_step
 * once the instruction finishes.
 */
static void note_abort(arm_cpu_t *c, uint32_t fsr, uint32_t va) {
    if (c->abort_pending) return;          /* keep the first fault */
    c->abort_pending = true;
    c->abort_fsr = fsr;
    c->abort_far = va;
}

static inline bool note_bus_failure(arm_cpu_t *c, uint32_t va) {
    if (!arm_bus_access_failed(c->bus)) return false;
    note_abort(c, ARM_MMU_BUS_FAILURE, va);
    return true;
}

/* Decode counts the instruction before executing it. A host capability stop
 * does not retire; reverse that increment, including unsigned wraparound. */
static arm_status_t halt_failed_instruction(arm_cpu_t *c) {
    c->cycles--;
    return ARM_HALT;
}

static void note_alignment_abort(arm_cpu_t *c, uint32_t va, bool write) {
    note_abort(c, ARM_FSR_ALIGNMENT | (write ? (1u << 11) : 0u), va);
}

static inline uint32_t legacy_rotate_word(uint32_t v, unsigned byte_offset) {
    unsigned n = (byte_offset & 3u) * 8u;
    return n ? (v >> n) | (v << (32u - n)) : v;
}

/* ARMv7 removed the U=0 legacy alignment model. Its ordinary accesses use
 * byte addresses even when a raw SCTLR value has bit 22 clear; A still
 * enables alignment checking. Keep ARM1176's selectable behavior intact. */
static inline bool cpu_unaligned_support(const arm_cpu_t *c) {
    return c->arch == ARM_ARCH_V7_CORTEX_A8 || c->arch == ARM_ARCH_V7_SWIFT ||
           (c->cp15.sctlr & ARM_SCTLR_U) != 0u;
}

/* In the U=0/A=0 legacy model an odd ordinary halfword access is
 * architecturally UNPREDICTABLE (ARM1176 TRM Table 4-3). The memory interface
 * might align it down internally, but software is not entitled to that value. */
static inline bool legacy_halfword_unpredictable(const arm_cpu_t *c,
                                                  uint32_t va) {
    return (va & 1u) != 0u &&
           !cpu_unaligned_support(c) && (c->cp15.sctlr & ARM_SCTLR_A) == 0u;
}
/*
 * Page-crossing unaligned accesses.
 *
 * XNU clears SCTLR.A and sets SCTLR.U (see the SCTLR write at __start+0x16c),
 * so unaligned LDR/STR/LDRH/STRH are legal and the kernel and libSystem use
 * them freely. Translation, however, maps one page: an access whose bytes
 * straddle a 4 KB boundary lives in two pages that are almost never physically
 * adjacent, and it can be permitted in the first and faulting in the second.
 * Translating the base once and issuing one bus access at that PA reads the
 * wrong bytes in the first case and raises no fault at all in the second.
 *
 * A crossing access is therefore split at the boundary and each side is
 * translated on its own. Two deliberate choices:
 *
 *  - ORDER. The pieces are performed in ascending address order, so the piece
 *    that faults first in program order is the one whose fault is reported.
 *    note_abort keeps the first fault, and the VA handed to it is the address
 *    of the byte that actually faulted — for a second-page fault that is the
 *    page-aligned boundary, which is what DFAR must hold. sleh_abort page-
 *    aligns DFAR and maps in that page; reporting the base instead would map
 *    the page the access already had and spin on the same instruction forever.
 *    This is the same rule the LDM/STM path already follows.
 *
 *  - A STORE THAT FAULTS ON ITS SECOND PAGE LEAVES THE FIRST PAGE WRITTEN.
 *    The ARM abort model is base-*register*-restored: it restores Rn and the
 *    destination registers, and says nothing about undoing memory. Hardware
 *    breaks a crossing access into separate bus transactions and has no way to
 *    retract one that has already completed, so on a real ARM1176 the low bytes
 *    are in memory when the abort is taken. Buffering the whole store and
 *    committing it only if both translations succeed would be *stronger* than
 *    the architecture and would hide exactly the class of bug this exists to
 *    expose. It is also safe under re-execution: the handler maps the second
 *    page and restarts the instruction, which rewrites the same low bytes with
 *    the same values. (A load is different, and is already handled: its result
 *    is returned as a value and every caller drops it when abort_pending is
 *    set, so no register moves.)
 *
 * Only the crossing case is split. A non-crossing access — aligned or not —
 * still goes through one translation and one bus call of its natural width, so
 * device registers keep seeing whole-word transactions.
 *
 * LDRD/STRD and LDM/STM need nothing extra: they are built from per-word
 * mem_r32/mem_w32 calls at ascending addresses, so each word that happens to
 * straddle a boundary is split here, in the right order, by itself.
 *
 * The `priv` argument is explicit because the translation-mode load/stores
 * (LDRT/STRT/LDRBT/STRBT, encoded P==0 && W==1) must translate as *unprivileged*
 * even when executing in a privileged mode. That is precisely the mechanism a
 * kernel uses to touch user memory safely, so getting it wrong would let a
 * guest kernel read pages it should fault on. */
#define ARM_PAGE_MASK 0xfffu

/* Does an n-byte access starting at va span two 4 KB pages? n is 2 or 4, so the
 * access can straddle at most one boundary. */
static inline bool mem_crosses_page(uint32_t va, unsigned n) {
    return ((va & ARM_PAGE_MASK) + n) > (ARM_PAGE_MASK + 1u);
}

/* Byte-at-a-time little-endian read across a page boundary, re-translating at
 * each page. Returns 0 with the abort latched if either side faults. */
static uint32_t mem_read_crossing(arm_cpu_t *c, uint32_t va, unsigned n, bool priv) {
    uint32_t val = 0, page_pa = 0;
    for (unsigned i = 0; i < n; i++) {
        uint32_t a = va + i;
        if (i == 0u || (a & ARM_PAGE_MASK) == 0u) {
            uint32_t pa, f = arm_mmu_translate(c, a, ARM_ACCESS_READ, priv, &pa);
            if (f) { note_abort(c, f, a); return 0; }
            page_pa = pa & ~ARM_PAGE_MASK;
        }
        uint8_t part = c->bus->read8(c->bus->ctx, page_pa | (a & ARM_PAGE_MASK));
        if (note_bus_failure(c, a)) return 0u;
        val |= (uint32_t)part << (8u * i);
    }
    return val;
}

/* The storing mirror. Bytes already written stay written if a later page
 * faults — see the note above. */
static void mem_write_crossing(arm_cpu_t *c, uint32_t va, unsigned n, uint32_t v,
                               bool priv) {
    uint32_t page_pa = 0;
    for (unsigned i = 0; i < n; i++) {
        uint32_t a = va + i;
        if (i == 0u || (a & ARM_PAGE_MASK) == 0u) {
            uint32_t pa, f = arm_mmu_translate(c, a, ARM_ACCESS_WRITE, priv, &pa);
            if (f) { note_abort(c, f, a); return; }
            page_pa = pa & ~ARM_PAGE_MASK;
        }
        c->bus->write8(c->bus->ctx, page_pa | (a & ARM_PAGE_MASK),
                       (uint8_t)(v >> (8u * i)));
        if (note_bus_failure(c, a)) return;
    }
}

/*
 * The data-read block cache. See the dread[] comment in arm.h for why this is
 * reads-only and why privilege is in the index as well as the tag.
 */
static inline unsigned dread_slot(uint32_t va, bool priv) {
    return (unsigned)(((va >> 10) + (priv ? ARM_DREAD_ENTRIES / 2u : 0u))
                      & (ARM_DREAD_ENTRIES - 1u));
}
static inline uint32_t dread_tag(uint32_t va, bool priv) {
    return (va & ~ARM_DREAD_BLK_MASK) | (priv ? 1u : 0u);
}

/*
 * A host pointer for an n-byte read at va, or NULL to take the slow path.
 *
 * Refuses an access that leaves the block, which is both a permission
 * question (ARMv6 legacy small pages carry one set of AP bits per 1 KB
 * subpage) and a bounds one (host_ram only vouched for these 0x400 bytes, and
 * the last block of RAM has nothing valid after it).
 *
 * Never latches an abort and never installs anything: filling is the slow
 * path's job, because only the slow path has done the walk that proves the
 * access is permitted at all.
 */
static inline const uint8_t *dread_hit(arm_cpu_t *c, uint32_t va, unsigned n,
                                       bool priv) {
#ifdef S5LBOX_NO_DREAD
    /* §9.5's oracle: a pure cache must not change a single retired
     * instruction, so a build with it disabled is the comparison. */
    (void)va; (void)n; (void)priv;
    c->dread_misses++;
    return NULL;
#else
    if (((va & ARM_DREAD_BLK_MASK) + n) > (ARM_DREAD_BLK_MASK + 1u))
        { c->dread_misses++; return NULL; }
    const unsigned slot = dread_slot(va, priv);
    if (!c->dread[slot].host ||
        c->dread[slot].tag != dread_tag(va, priv) ||
        c->dread[slot].gen != c->tlb_gen)
        { c->dread_misses++; return NULL; }
    c->dread_hits++;
    return c->dread[slot].host + (va & ARM_DREAD_BLK_MASK);
#endif
}

/* Install the block a successful walk just resolved, when it is plain RAM.
 * `pa` keeps va's low bits, so the offset within the block is the same on
 * both sides and the pointer lands exactly where bus_read would have. */
static inline void dread_fill(arm_cpu_t *c, uint32_t va, uint32_t pa,
                              bool priv) {
#ifdef S5LBOX_NO_DREAD
    (void)c; (void)va; (void)pa; (void)priv;
    return;
#else
    if (!c->bus->host_ram) return;
    uint8_t *blk = c->bus->host_ram(c->bus->ctx, pa & ~ARM_DREAD_BLK_MASK,
                                    ARM_DREAD_BLK_MASK + 1u);
    if (!blk) return;
    const unsigned slot = dread_slot(va, priv);
    c->dread[slot].host = blk;
    c->dread[slot].tag  = dread_tag(va, priv);
    c->dread[slot].gen  = c->tlb_gen;
#endif
}

/* The write cache repeats dread's proven translation key, but it is live only
 * when the frontend supplies host_ram_write. That separate callback is the
 * permission to bypass bus write observers; host_ram alone is never enough. */
static inline uint8_t *dwrite_hit(arm_cpu_t *c, uint32_t va, unsigned n,
                                  bool priv) {
    if (!c->bus->host_ram_write) return NULL;
    if (((va & ARM_DREAD_BLK_MASK) + n) > (ARM_DREAD_BLK_MASK + 1u)) {
        c->dwrite_misses++;
        return NULL;
    }
    const unsigned slot = dread_slot(va, priv);
    if (!c->dwrite[slot].host ||
        c->dwrite[slot].tag != dread_tag(va, priv) ||
        c->dwrite[slot].gen != c->tlb_gen) {
        c->dwrite_misses++;
        return NULL;
    }
    c->dwrite_hits++;
    return c->dwrite[slot].host + (va & ARM_DREAD_BLK_MASK);
}

static inline void dwrite_fill(arm_cpu_t *c, uint32_t va, uint32_t pa,
                               bool priv) {
    if (!c->bus->host_ram_write) return;
    uint8_t *blk = c->bus->host_ram_write(
        c->bus->ctx, pa & ~ARM_DREAD_BLK_MASK, ARM_DREAD_BLK_MASK + 1u);
    if (!blk) return;
    const unsigned slot = dread_slot(va, priv);
    c->dwrite[slot].host = blk;
    c->dwrite[slot].tag = dread_tag(va, priv);
    c->dwrite[slot].gen = c->tlb_gen;
}

#define MEM_READ(bits)                                                        \
    static uint##bits##_t mem_r##bits##_as(arm_cpu_t *c, uint32_t va, bool priv) { \
        if (note_bus_failure(c, va)) return 0;                               \
        uint32_t original = va;                                               \
        if ((bits) > 8 && (va & ((bits) / 8u - 1u)) != 0u) {                 \
            if ((c->cp15.sctlr & ARM_SCTLR_A) != 0u) {                       \
                note_alignment_abort(c, va, false); return 0;                 \
            }                                                                 \
            if (!cpu_unaligned_support(c))                                   \
                va &= ~((bits) / 8u - 1u);                                   \
        }                                                                     \
        uint##bits##_t value;                                                 \
        if (mem_crosses_page(va, (bits) / 8u))                               \
            value = (uint##bits##_t)mem_read_crossing(c, va, (bits) / 8u, priv); \
        else {                                                                \
            const uint8_t *dh = dread_hit(c, va, (bits) / 8u, priv);          \
            if (dh) {                                                         \
                memcpy(&value, dh, (bits) / 8u);                              \
            } else {                                                          \
                uint32_t pa, f = arm_mmu_translate(c, va, ARM_ACCESS_READ,    \
                                                   priv, &pa);                \
                if (f) { note_abort(c, f, va); return 0; }                    \
                value = c->bus->read##bits(c->bus->ctx, pa);                 \
                if (note_bus_failure(c, va)) return 0;                       \
                dread_fill(c, va, pa, priv);                                  \
            }                                                                 \
        }                                                                     \
        if ((bits) == 32 && original != va)                                  \
            value = (uint##bits##_t)legacy_rotate_word((uint32_t)value, original & 3u); \
        return value;                                                         \
    }                                                                         \
    static inline uint##bits##_t mem_r##bits(arm_cpu_t *c, uint32_t va) {     \
        return mem_r##bits##_as(c, va, cpu_is_priv(c));                       \
    }
#define MEM_WRITE(bits)                                                       \
    static void mem_w##bits##_as(arm_cpu_t *c, uint32_t va, uint##bits##_t v, \
                                  bool priv) {                                 \
        if (note_bus_failure(c, va)) return;                                 \
        if ((bits) > 8 && (va & ((bits) / 8u - 1u)) != 0u) {                 \
            if ((c->cp15.sctlr & ARM_SCTLR_A) != 0u) {                       \
                note_alignment_abort(c, va, true); return;                    \
            }                                                                 \
            if (!cpu_unaligned_support(c))                                   \
                va &= ~((bits) / 8u - 1u);                                   \
        }                                                                     \
        if (mem_crosses_page(va, (bits) / 8u)) {                              \
            mem_write_crossing(c, va, (bits) / 8u, v, priv); return;          \
        }                                                                     \
        uint8_t *dw = dwrite_hit(c, va, (bits) / 8u, priv);                   \
        if (dw) { memcpy(dw, &v, (bits) / 8u); return; }                      \
        uint32_t pa, f = arm_mmu_translate(c, va, ARM_ACCESS_WRITE, priv, &pa);\
        if (f) { note_abort(c, f, va); return; }                              \
        c->bus->write##bits(c->bus->ctx, pa, v);                              \
        if (note_bus_failure(c, va)) return;                                 \
        dwrite_fill(c, va, pa, priv);                                         \
    }                                                                         \
    static inline void mem_w##bits(arm_cpu_t *c, uint32_t va, uint##bits##_t v) {\
        mem_w##bits##_as(c, va, v, cpu_is_priv(c));                           \
    }
/* A byte access can never cross a page — (va & 0xfff) + 1 cannot exceed 0x1000 —
 * so the test is unconditionally false in the 8-bit accessors and the split path
 * there is dead. */
MEM_READ(32)  MEM_READ(16)  MEM_READ(8)
MEM_WRITE(32) MEM_WRITE(16) MEM_WRITE(8)

/* Multiword and coprocessor transfers are stricter than ordinary halfword and
 * word accesses. With U set, any misalignment is an alignment fault regardless
 * of A. In legacy U=0/A=0 mode the ARM1176 aligns the transfer down instead. */
static bool prepare_multiword_address(arm_cpu_t *c, uint32_t *va,
                                      unsigned alignment, bool write) {
    uint32_t mask = alignment - 1u;
    if ((*va & mask) == 0u) return true;
    if (cpu_unaligned_support(c) || (c->cp15.sctlr & ARM_SCTLR_A) != 0u) {
        note_alignment_abort(c, *va, write);
        return false;
    }
    *va &= ~mask;
    return true;
}

/* Exclusive accesses do not get the legacy align-down behavior. If U or A is
 * set the ARM1176 reports an alignment fault; in the legacy 00 configuration
 * they are architecturally UNPREDICTABLE. SWP is the exception and has explicit
 * legacy WLoad+WStore semantics; its decoder handles that separately. */
static bool prepare_sync_address(arm_cpu_t *c, uint32_t va, unsigned alignment,
                                 bool write, arm_status_t *status) {
    if ((va & (alignment - 1u)) == 0u) return true;
    if (cpu_unaligned_support(c) || (c->cp15.sctlr & ARM_SCTLR_A) != 0u) {
        note_alignment_abort(c, va, write);
        *status = ARM_OK;
    } else {
        *status = ARM_UNDEFINED;
    }
    return false;
}

/* VFP uses the coprocessor alignment rules, not the ordinary LDR/STR rules. */
static uint32_t vfp_mem_r32(arm_cpu_t *c, uint32_t va) {
    if (!prepare_multiword_address(c, &va, 4u, false)) return 0u;
    return mem_r32(c, va);
}
static void vfp_mem_w32(arm_cpu_t *c, uint32_t va, uint32_t v) {
    if (!prepare_multiword_address(c, &va, 4u, true)) return;
    mem_w32(c, va, v);
}

/* The VFP unit reaches memory through the interpreter's own translating
 * accessors, so a VLDM that crosses into an unmapped page latches the fault
 * exactly like an LDM would and arm_step converts it to a data abort. */
static const vfp_bus_t g_vfp_bus = { vfp_mem_r32, vfp_mem_w32 };

bool arm_mode_is_valid(uint32_t mode) {
    switch (mode & ARM_CPSR_MODE_MASK) {
        case ARM_MODE_USR: case ARM_MODE_FIQ: case ARM_MODE_IRQ:
        case ARM_MODE_SVC: case ARM_MODE_ABT: case ARM_MODE_UND:
        case ARM_MODE_SYS:
            return true;
        default:
            return false;
    }
}

arm_bank_t arm_bank_of_mode(uint32_t mode) {
    switch (mode & ARM_CPSR_MODE_MASK) {
        case ARM_MODE_FIQ: return ARM_BANK_FIQ;
        case ARM_MODE_IRQ: return ARM_BANK_IRQ;
        case ARM_MODE_SVC: return ARM_BANK_SVC;
        case ARM_MODE_ABT: return ARM_BANK_ABT;
        case ARM_MODE_UND: return ARM_BANK_UND;
        default:           return ARM_BANK_USR;   /* USR and SYS share a bank */
    }
}

void arm_set_mode(arm_cpu_t *c, uint32_t mode) {
    uint32_t old = c->cpsr & ARM_CPSR_MODE_MASK;
    mode &= ARM_CPSR_MODE_MASK;
    if (!arm_mode_is_valid(mode)) return;
    arm_bank_t ob = arm_bank_of_mode(old), nb = arm_bank_of_mode(mode);

    if (ob != nb) {
        /* Park the outgoing bank, then load the incoming one. */
        c->bank_r13[ob] = c->r[13];
        c->bank_r14[ob] = c->r[14];

        /* FIQ additionally banks r8–r12. */
        if (ob == ARM_BANK_FIQ) {
            for (int i = 0; i < 5; i++) { c->fiq_r8_12[i] = c->r[8+i]; c->r[8+i] = c->usr_r8_12[i]; }
        } else if (nb == ARM_BANK_FIQ) {
            for (int i = 0; i < 5; i++) { c->usr_r8_12[i] = c->r[8+i]; c->r[8+i] = c->fiq_r8_12[i]; }
        }

        c->r[13] = c->bank_r13[nb];
        c->r[14] = c->bank_r14[nb];
    }
    c->cpsr = (c->cpsr & ~ARM_CPSR_MODE_MASK) | mode;
}

/*
 * Access a register as the USER bank sees it, whatever mode we are in. Only
 * r8-r14 differ, and only for FIQ (r8-r12) and the privileged modes (r13-r14).
 */
static uint32_t reg_read_user(const arm_cpu_t *c, uint32_t pc, unsigned i) {
    arm_bank_t cur = arm_bank_of_mode(c->cpsr);
    if (i == 15) return pc + 8;
    if (cur == ARM_BANK_USR) return c->r[i];
    if (i == 13) return c->bank_r13[ARM_BANK_USR];
    if (i == 14) return c->bank_r14[ARM_BANK_USR];
    if (i >= 8 && i <= 12 && cur == ARM_BANK_FIQ) return c->usr_r8_12[i - 8];
    return c->r[i];
}

static void reg_write_user(arm_cpu_t *c, unsigned i, uint32_t v) {
    arm_bank_t cur = arm_bank_of_mode(c->cpsr);
    if (cur == ARM_BANK_USR) { c->r[i] = v; return; }
    if (i == 13) { c->bank_r13[ARM_BANK_USR] = v; return; }
    if (i == 14) { c->bank_r14[ARM_BANK_USR] = v; return; }
    if (i >= 8 && i <= 12 && cur == ARM_BANK_FIQ) { c->usr_r8_12[i - 8] = v; return; }
    c->r[i] = v;
}

/* ARMv7 ITSTATE is split across CPSR[15:10] and CPSR[26:25]. */
#define ARM_IT_MASK 0x0600fc00u
static unsigned thumb_it_state(const arm_cpu_t *c) {
    return ((c->cpsr >> 8) & 0xfcu) | ((c->cpsr >> 25) & 3u);
}
static void thumb_set_it_state(arm_cpu_t *c, unsigned state) {
    c->cpsr = (c->cpsr & ~ARM_IT_MASK) | ((state & 0xfcu) << 8) | ((state & 3u) << 25);
}
static void thumb_advance_it(arm_cpu_t *c, unsigned state) {
    thumb_set_it_state(c, (state & 7u) ? (state & 0xe0u) | ((state << 1) & 0x1fu) : 0u);
}

/* Enter an exception: bank in the handler mode, stash the return address in its
 * LR and the old CPSR in its SPSR, mask interrupts, and vector the PC.
 * CP15 SCTLR.V relocates the vector table to 0xFFFF0000. */
static void take_exception(arm_cpu_t *c, uint32_t vector, uint32_t mode,
                           uint32_t ret_addr, bool mask_fiq, uint32_t *next) {
    uint32_t saved = c->cpsr;
    arm_set_mode(c, mode);
    c->spsr[arm_bank_of_mode(mode)] = saved;
    c->r[14] = ret_addr;
    c->cpsr |= ARM_CPSR_I;                 /* IRQs off on entry */
    if (mask_fiq) c->cpsr |= ARM_CPSR_F;
    /*
     * ARM ARM (ARMv6, DDI0100I) A2.6: entry to Prefetch Abort, Data Abort, IRQ
     * and FIQ additionally sets CPSR.A, masking imprecise aborts; Undefined and
     * SWI leave it alone. Nothing in this machine raises an imprecise abort, so
     * the bit masks nothing — but the guest reads it. Every SPSR XNU saves and
     * every CPSR it prints on a panic carries it, and a nested exception taken
     * inside an abort handler must see A already set in the SPSR it stacks.
     */
    if (c->arch != ARM_ARCH_V4T &&
        (vector == ARM_VEC_PREFETCH || vector == ARM_VEC_DATA_ABORT ||
         vector == ARM_VEC_IRQ      || vector == ARM_VEC_FIQ))
        c->cpsr |= ARM_CPSR_A;
    c->cpsr &= ~ARM_CPSR_T;                /* exceptions enter in ARM state */
    if (arm_arch_uses_thumb2_encoding(c->arch))
        thumb_set_it_state(c, 0u);         /* SPSR retains the return IT state */
    /*
     * CPSR.E <- SCTLR.EE (ARM ARM, ARMv6, B4.1.1 and the exception-entry
     * pseudocode in A2.6). Not "leave E alone": the handler must start in the
     * endianness the system control register names, whatever the interrupted
     * code had selected with SETEND. We never set SCTLR.EE and SETEND BE traps,
     * so in practice this always clears E — but writing it as an assignment
     * from EE rather than an unconditional clear keeps the rule intact if a
     * guest ever sets E through MSR CPSR_x, which our MSR mask does permit.
     */
    set_flag(c, ARM_CPSR_E, (c->cp15.sctlr & ARM_SCTLR_EE) != 0);
    /*
     * Taking an exception clears the exclusive monitor. Without this, an
     * interrupt landing between a thread's LDREX and its STREX leaves the tag
     * intact, so the preempted thread's STREX still succeeds after the
     * preempting thread has taken the same lock — two owners of one spinlock.
     * This is invisible until interrupts actually fire, which is why it
     * survived until the timer started working.
     */
    c->excl_valid = false;
    *next = ((c->cp15.sctlr & ARM_SCTLR_V) ? 0xffff0000u : 0u) + vector;
}

/* Complete a data abort latched by the translating memory helpers. This is a
 * helper rather than only arm_step's tail path because unconditional SRS/RFE
 * return directly from their decoder and must take the same exception there. */
static arm_status_t take_pending_data_abort(arm_cpu_t *c, uint32_t pc) {
    uint32_t vec;
    c->abort_pending = false;
    /* An unavailable physical bus operation is a host capability boundary,
     * not an architectural abort that a guest handler can repair. */
    if (c->abort_fsr == ARM_MMU_BUS_FAILURE) return halt_failed_instruction(c);
    c->cp15.dfsr = c->abort_fsr;
    c->cp15.dfar = c->abort_far;
    take_exception(c, ARM_VEC_DATA_ABORT, ARM_MODE_ABT, pc + 8u, false, &vec);
    c->r[15] = vec;
    return ARM_OK;
}

/* ============================ the Undefined-instruction discrimination =====
 *
 * Everything this core cannot execute returns ARM_UNDEFINED, which stops the
 * machine and prints the encoding and PC. That loudness is the point: it names
 * the next instruction to implement instead of letting the guest run on
 * fabricated results.
 *
 * There is exactly one family of encodings where stopping is WRONG, because
 * the guest is architecturally supposed to see the Undefined exception and
 * handle it. XNU does not leave VFP on. It clears FPEXC.EN and enables VFP
 * lazily, per thread: the first VFP instruction a thread executes is MEANT to
 * be undefined, and the kernel's handler turns VFP on and re-runs it.
 *
 *   _fleh_undef  0xc0067ff8  MRS sp,spsr; TST sp,#0x20; SUBEQ lr,lr,#4;
 *                            SUBNE lr,lr,#2  -> BL _sleh_undef
 *   _sleh_undef  0xc006c184  reads SPSR.T from the saved state, then matches
 *                            the faulting word against six masks (below). On a
 *                            match it calls _get_vfp_enabled (0xc006994c,
 *                            "VMRS r0,FPEXC; AND r1,r0,#0x40000000"):
 *                              FPEXC.EN == 0 -> _vfp_trap -> _vfp_switch,
 *                                 which sets FPEXC.EN and returns WITHOUT
 *                                 advancing PC, so the instruction re-runs;
 *                              FPEXC.EN != 0 -> falls through to
 *                                 EXC_BAD_INSTRUCTION (SIGILL / panic).
 *
 * That second branch is what makes this safe. The kernel itself refuses to
 * treat a VFP encoding as a lazy-enable fault once VFP is already on. So the
 * rule below is not a guess and not a blanket "vector everything":
 *
 *   VFP/SIMD encoding AND VFP currently unavailable -> vector the guest.
 *       Positively identified: this is the lazy-enable path, and the only
 *       thing the guest can do with it is turn VFP on and retry.
 *   VFP/SIMD encoding AND VFP already enabled       -> ARM_UNDEFINED, halt.
 *       We would have to actually compute a floating-point result. Vectoring
 *       here would hand the guest an encoding its own handler classifies as
 *       an illegal instruction, i.e. we would convert "not implemented" into
 *       a SIGILL in launchd and lose the diagnostic entirely.
 *   Anything else                                   -> ARM_UNDEFINED, halt.
 *
 * Because the trap is one-shot per thread, this cannot loop: after the guest
 * enables VFP the retry lands in the second case and stops loudly, naming the
 * exact instruction. Deliberately NOT vectored, though _sleh_undef also
 * recognises them: the ARM/Thumb breakpoints 0xE7FFDEFE / 0xDEFE, which mean
 * the guest has trapped on purpose and we want to see where.
 */

/*
 * The six masks are copied bit for bit out of _sleh_undef's ARM-state branch at
 * 0xc006c368 (its literal pool at 0xc006c50c). Using the kernel's own test
 * rather than one derived from the ARM ARM is deliberate: the set we vector is
 * then, by construction, exactly the set the shipped handler claims it can
 * handle. Anything outside it reaches the guest's "illegal instruction" path,
 * so it must reach ours instead.
 *
 *   0xfe000000/0xf2000000  Advanced SIMD data processing
 *   0x0f000e10/0x0e000a00  VFP data processing            (CDP  cp10/cp11)
 *   0x0e000e00/0x0c000a00  VFP load/store                 (LDC/STC cp10/cp11)
 *   0xff100000/0xf4000000  Advanced SIMD element/structure load/store
 *   0x0f000e10/0x0e000a10  VFP 32-bit register transfer   (MCR/MRC cp10/cp11)
 *   0x0fe00e00/0x0c400a00  VFP 64-bit register transfer   (MCRR/MRRC cp10/11)
 *
 * There is no Thumb counterpart here. _sleh_undef has one (0xc006c420, masks
 * 0xef000e10/0xee000a00 and friends) because the same source builds for
 * ARMv7, but the ARM1176JZF-S is ARMv6 and has no Thumb-2: Thumb state on this
 * part cannot encode a coprocessor instruction at all, so no Thumb encoding
 * can ever be a lazy-VFP fault.
 */
static bool insn_is_vfp_space(uint32_t insn) {
    return (insn & 0xfe000000u) == 0xf2000000u
        || (insn & 0x0f000e10u) == 0x0e000a00u
        || (insn & 0x0e000e00u) == 0x0c000a00u
        || (insn & 0xff100000u) == 0xf4000000u
        || (insn & 0x0f000e10u) == 0x0e000a10u
        || (insn & 0x0fe00e00u) == 0x0c400a00u;
}

/* VLD1/VST1 multiple single elements, A1/T1 (DDI0406C.b A8.8.320/404).
 * Lane/replicate and interleaved structure families have separate encodings.
 * Keep unsupported element sizes in the checked space so EN=0 cannot turn
 * a capability stop into a guest lazy-enable fault. */
static bool a8_neon_single_elements_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xf9000000u : 0xf4000000u;
    if (c->arch != ARM_ARCH_V7_CORTEX_A8 || (insn & 0xff900000u) != prefix) return false;
    unsigned type = (insn >> 8) & 15u;
    return type == 7u || type == 10u || type == 6u || type == 2u;
}

/* VLD1 single element to all lanes (A8.8.322). The two-register form can
 * start at an odd D register; both registers receive the same single read. */
static bool a8_neon_replicate_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xf9a00c00u : 0xf4a00c00u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb00f00u) == prefix;
}

static arm_status_t exec_a8_neon_replicate(arm_cpu_t *c, uint32_t insn) {
    unsigned size = (insn >> 6) & 3u, regs = 1u + ((insn >> 5) & 1u);
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned rn = (insn >> 16) & 15u, rm = insn & 15u;
    bool align = (insn & (1u << 4)) != 0u;
    if (size != 2u || rn == 15u || d + regs > 32u) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;
    uint32_t address = c->r[rn];
    if (address & 3u) {
        if (align || (c->cp15.sctlr & ARM_SCTLR_A)) {
            note_alignment_abort(c, address, false);
            return ARM_OK;
        }
        return ARM_UNDEFINED; /* Standard unaligned A=0 MemU remains separate. */
    }
    uint32_t updated = address + (rm == 13u ? 4u : rm == 15u ? 0u : c->r[rm]);
    uint32_t value = mem_r32(c, address);
    if (c->abort_pending || arm_bus_access_failed(c->bus)) return ARM_OK;
    uint64_t replicated = (uint64_t)value << 32 | value;
    for (unsigned r = 0; r < regs; r++) vfp_set_d(c, d + r, replicated);
    /* Preserve both destinations and the original base across a failed read. */
    if (rm != 15u) c->r[rn] = updated;
    return ARM_OK;
}

/* VLD1/VST1 single element to/from one lane (A8.8.321/405). Only naturally
 * aligned .32 transfers are implemented; other sizes stay checked. */
static bool a8_neon_lane_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xf9800000u : 0xf4800000u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xff900300u) == prefix &&
        !a8_neon_replicate_space(c, insn);
}

static arm_status_t exec_a8_neon_lane(arm_cpu_t *c, uint32_t insn) {
    unsigned size = (insn >> 10) & 3u, index_align = (insn >> 4) & 15u;
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned rn = (insn >> 16) & 15u, rm = insn & 15u;
    bool load = (insn & (1u << 21)) != 0u;
    if (size != 2u || rn == 15u || ((index_align & 7u) != 0u && (index_align & 7u) != 3u))
        return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;
    uint32_t address = c->r[rn];
    if (address & 3u) {
        if ((index_align & 3u) || (c->cp15.sctlr & ARM_SCTLR_A)) {
            note_alignment_abort(c, address, !load);
            return ARM_OK;
        }
        return ARM_UNDEFINED; /* Standard unaligned A=0 MemU remains separate. */
    }
    uint32_t updated = address + (rm == 13u ? 4u : rm == 15u ? 0u : c->r[rm]);
    unsigned shift = (index_align >> 3) * 32u;
    uint32_t value;
    if (load) value = mem_r32(c, address);
    else {
        value = (uint32_t)(vfp_get_d(c, d) >> shift);
        mem_w32(c, address, value);
    }
    if (c->abort_pending || arm_bus_access_failed(c->bus)) return ARM_OK;
    if (load) {
        uint64_t mask = UINT64_C(0xffffffff) << shift;
        vfp_set_d(c, d, (vfp_get_d(c, d) & ~mask) | (uint64_t)value << shift);
    }
    /* B1.9.8 restores the base on synchronous aborts. Delay both results
     * until the single element completed, also preserving checked retries. */
    if (rm != 15u) c->r[rn] = updated;
    return ARM_OK;
}

/* VLD2/VST2 multiple structures (A8.8.323/406), currently .32 only.
 * Types8/9 select one register per component, adjacent or spaced by2;
 * type3 selects two adjacent registers per component. */
static bool a8_neon_pairs_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xf9000000u : 0xf4000000u;
    if (c->arch != ARM_ARCH_V7_CORTEX_A8 || (insn & 0xff900000u) != prefix) return false;
    unsigned type = (insn >> 8) & 15u;
    return type == 3u || type == 8u || type == 9u;
}

static arm_status_t exec_a8_neon_pairs(arm_cpu_t *c, uint32_t insn) {
    unsigned type = (insn >> 8) & 15u, size = (insn >> 6) & 3u, align = (insn >> 4) & 3u;
    unsigned regs = type == 3u ? 2u : 1u, inc = type == 8u ? 1u : 2u;
    unsigned first = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned rn = (insn >> 16) & 15u, rm = insn & 15u;
    bool load = (insn & (1u << 21)) != 0u;
    if (size != 2u || rn == 15u || first + inc + regs > 32u || (regs == 1u && align == 3u)) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;
    uint32_t address = c->r[rn];
    unsigned alignment = align ? 4u << align : 4u;
    if (address & (alignment - 1u)) {
        if (align || (c->cp15.sctlr & ARM_SCTLR_A)) {
            note_alignment_abort(c, address, !load);
            return ARM_OK;
        }
        return ARM_UNDEFINED; /* Standard unaligned transfers remain separate. */
    }
    uint32_t updated = address + (rm == 13u ? 16u * regs : rm == 15u ? 0u : c->r[rm]);
    for (unsigned r = 0; r < regs; r++)
     for (unsigned element = 0; element < 2u; element++)
      for (unsigned component = 0; component < 2u; component++, address += 4u) {
        unsigned d = first + r + component * inc, shift = element * 32u;
        if (load) {
            uint32_t word = mem_r32(c, address);
            if (c->abort_pending) return ARM_OK;
            uint64_t mask = UINT64_C(0xffffffff) << shift;
            vfp_set_d(c, d, (vfp_get_d(c, d) & ~mask) | (uint64_t)word << shift);
        } else {
            mem_w32(c, address, (uint32_t)(vfp_get_d(c, d) >> shift));
            if (c->abort_pending) return ARM_OK;
        }
      }
    /* Publish each completed .32 element in memory order, but keep the
     * original base across guest aborts and checked host-bus failures. */
    if (rm != 15u) c->r[rn] = updated;
    return ARM_OK;
}

/* Little-endian Cortex-A8 MemU for explicitly typed Normal-memory paths.
 * Callers supply 2 or 4 bytes. Preserve aligned word accesses for a .64
 * NEON element whose base is word-aligned but not doubleword-aligned.
 * Other shared load/store paths have not adopted this type boundary. */
static arm_status_t a8_normal_memu(arm_cpu_t *c, uint32_t address,
        unsigned size, bool write, bool priv, uint32_t *value) {
    if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;
    if ((address & (size - 1u)) && (c->cp15.sctlr & ARM_SCTLR_A)) {
        note_alignment_abort(c, address, write);
        return ARM_OK;
    }
    if (c->arch != ARM_ARCH_V7_CORTEX_A8) return ARM_UNDEFINED;
    /* A8's unaligned Device/SO case is UNPREDICTABLE, not the alignment
     * fault required by virtualization extensions (DDI0406C.b A3.2.2).
     * Stop before that byte's data access, retaining completed transfers.
     * Direct data caches do not yet enforce memory types, so bypass them. */
    if (!(address & (size - 1u))) {
        uint32_t pa;
        arm_memory_type_t type;
        uint32_t fsr = arm_mmu_translate_type(c, address,
            write ? ARM_ACCESS_WRITE : ARM_ACCESS_READ, priv, &pa, &type);
        if (fsr) { note_abort(c, fsr, address); return ARM_OK; }
        if (type != ARM_MEMORY_NORMAL) return ARM_UNDEFINED;
        uint32_t result = 0u;
        if (write) {
            if (size == 4u) c->bus->write32(c->bus->ctx, pa, *value);
            else c->bus->write16(c->bus->ctx, pa, (uint16_t)*value);
        } else {
            result = size == 4u ? c->bus->read32(c->bus->ctx, pa)
                               : c->bus->read16(c->bus->ctx, pa);
        }
        if (note_bus_failure(c, address)) return ARM_OK;
        if (!write) *value = result;
        return ARM_OK;
    }
    uint32_t result = 0u;
    for (unsigned i = 0; i < size; i++) {
        uint32_t va = address + i, pa;
        arm_memory_type_t type;
        uint32_t fsr = arm_mmu_translate_type(c, va,
            write ? ARM_ACCESS_WRITE : ARM_ACCESS_READ, priv, &pa, &type);
        if (fsr) { note_abort(c, fsr, va); return ARM_OK; }
        if (type != ARM_MEMORY_NORMAL) return ARM_UNDEFINED;
        if (write) {
            c->bus->write8(c->bus->ctx, pa, (uint8_t)(*value >> (8u * i)));
            if (note_bus_failure(c, va)) return ARM_OK;
        } else {
            uint32_t byte = c->bus->read8(c->bus->ctx, pa);
            if (note_bus_failure(c, va)) return ARM_OK;
            result |= byte << (8u * i);
        }
    }
    if (!write) *value = result;
    return ARM_OK;
}

static arm_status_t exec_a8_neon_single_elements(arm_cpu_t *c, uint32_t insn) {
    unsigned type = (insn >> 8) & 15u, size = (insn >> 6) & 3u, align = (insn >> 4) & 3u;
    unsigned count = type == 7u ? 1u : type == 10u ? 2u : type == 6u ? 3u : 4u;
    unsigned first = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned rn = (insn >> 16) & 15u, rm = insn & 15u;
    bool load = (insn & (1u << 21)) != 0u;
    if (size < 2u || rn == 15u || first + count > 32u ||
        (count != 4u && (count == 2u ? align == 3u : align >= 2u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;

    uint32_t address = c->r[rn];
    unsigned alignment = align ? 4u << align : 1u << size;
    bool unaligned = (address & (alignment - 1u)) != 0u;
    if (unaligned) {
        if (align || (c->cp15.sctlr & ARM_SCTLR_A)) {
            note_alignment_abort(c, address, !load);
            return ARM_OK;
        }
        /* A3.2: standard A=0 unaligned transfers require Normal memory.
         * This includes .64 elements with naturally aligned word halves. */
    }
    uint32_t updated = address + (rm == 13u ? count * 8u : rm == 15u ? 0u : c->r[rm]);
    for (unsigned r = 0; r < count; r++, address += 8u) {
        if (load) {
            uint32_t lo = 0u, hi = 0u;
            if (unaligned) {
                arm_status_t status = a8_normal_memu(c, address, 4u, false, cpu_is_priv(c), &lo);
                if (status != ARM_OK) return status;
            } else lo = mem_r32(c, address);
            if (c->abort_pending) return ARM_OK;
            /* A .32 load publishes each complete element; a .64 load
             * publishes the D register only after both word accesses. */
            if (size == 2u) vfp_set_d(c, first + r,
                (vfp_get_d(c, first + r) & UINT64_C(0xffffffff00000000)) | lo);
            if (unaligned) {
                arm_status_t status = a8_normal_memu(c, address + 4u, 4u, false, cpu_is_priv(c), &hi);
                if (status != ARM_OK) return status;
            } else hi = mem_r32(c, address + 4u);
            if (c->abort_pending) return ARM_OK;
            vfp_set_d(c, first + r, (uint64_t)hi << 32 | lo);
        } else {
            uint64_t value = vfp_get_d(c, first + r);
            for (unsigned half = 0; half < 2u; half++) {
                uint32_t word = (uint32_t)(value >> (32u * half));
                if (unaligned) {
                    arm_status_t status = a8_normal_memu(c, address + 4u * half, 4u, true, cpu_is_priv(c), &word);
                    if (status != ARM_OK) return status;
                } else mem_w32(c, address + 4u * half, word);
                if (c->abort_pending) return ARM_OK;
            }
        }
    }
    /* B1.9.8: synchronous aborts restore the base. Delayed publication also
     * permits retry after a checked host-bus failure, retaining the prefix. */
    if (rm != 15u) c->r[rn] = updated;
    return ARM_OK;
}

/* Advanced SIMD register Boolean operations (DDI0406C.b A8.8.287/289/290,
 * 315/358/360). U:op selects AND/BIC/ORR/ORN/EOR/BSL/BIT/BIF; Thumb moves
 * U from bit24 to bit28. VORR with identical sources is the VMOV alias. */
static bool a8_neon_bitwise_space(const arm_cpu_t *c, uint32_t insn) {
    if (c->arch != ARM_ARCH_V7_CORTEX_A8) return false;
    return (c->cpsr & ARM_CPSR_T) ? (insn & 0xef800f10u) == 0xef000110u
                                : (insn & 0xfe800f10u) == 0xf2000110u;
}

static arm_status_t exec_a8_neon_bitwise(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if (quad && ((d | n | m) & 1u)) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    unsigned op = ((insn >> 20) & 3u) |
        ((insn & (1u << ((c->cpsr & ARM_CPSR_T) ? 28u : 24u))) ? 4u : 0u);
    uint64_t result[2];
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t old = vfp_get_d(c, d + r), a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r);
        switch (op) {
        case 0: result[r] = a & b; break;
        case 1: result[r] = a & ~b; break;
        case 2: result[r] = a | b; break;
        case 3: result[r] = a | ~b; break;
        case 4: result[r] = a ^ b; break;
        case 5: result[r] = (a & old) | (b & ~old); break;
        case 6: result[r] = (a & b) | (old & ~b); break;
        default: result[r] = (old & b) | (a & ~b); break;
        }
    }
    /* Read every operand before publishing an aliased destination. These
     * raw bits neither consult nor modify FPSCR, CPSR or the host FP state. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VEXT A1/T1 (DDI0406C.b A8.8.316). The four-bit immediate is measured
 * in bytes; .16/.32/.64 spellings are assembler aliases, not size fields. */
static bool a8_neon_extract_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xefb00000u : 0xf2b00000u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb00010u) == prefix;
}

static arm_status_t exec_a8_neon_extract(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    unsigned offset = (insn >> 8) & 15u;
    if ((quad && ((d | n | m) & 1u)) || (!quad && offset >= 8u)) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t source[4], result[2];
    for (unsigned r = 0; r <= quad; r++) {
        source[r] = vfp_get_d(c, n + r);
        source[1u + quad + r] = vfp_get_d(c, m + r);
    }
    unsigned word = offset / 8u, shift = (offset % 8u) * 8u;
    for (unsigned r = 0; r <= quad; r++) {
        result[r] = source[word + r] >> shift;
        if (shift) result[r] |= source[word + r + 1u] << (64u - shift);
    }
    /* Read both full operands before an aliased write. A zero shift is a
     * word copy, avoiding C's undefined shift by64. All flags are untouched. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VREV16/32/64 A1/T1, DDI0406C.b A8.8.386. Keep the reserved op/size
 * combinations in this allocation so they fail before access checks. */
static bool a8_neon_reverse_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xffb00000u : 0xf3b00000u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb30e10u) == prefix;
}

static arm_status_t exec_a8_neon_reverse(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    unsigned op = (insn >> 7) & 3u, size = (insn >> 18) & 3u;
    if (op + size >= 3u || (quad && ((d | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t result[2];
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t value = vfp_get_d(c, m + r);
        /* Swap successively larger groups, leaving each element intact.
         * Q forms reverse within each D word, never across the pair. */
        if (!size) value = ((value & UINT64_C(0x00ff00ff00ff00ff)) << 8) |
            ((value >> 8) & UINT64_C(0x00ff00ff00ff00ff));
        if (op <= 1u && size <= 1u) value = ((value & UINT64_C(0x0000ffff0000ffff)) << 16) |
            ((value >> 16) & UINT64_C(0x0000ffff0000ffff));
        if (!op) value = (value << 32) | (value >> 32);
        result[r] = value;
    }
    /* Complete reads before in-place writes; all FP/core flags unchanged. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VABS/VNEG.F32 A1/T1 (DDI0406C.b A8.8.280/355). Keep F=1 size
 * encodings together so reserved widths stop before availability checks. */
static bool a8_neon_sign_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xffb10700u : 0xf3b10700u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb30f10u) == prefix;
}

static arm_status_t exec_a8_neon_sign(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if (((insn >> 18) & 3u) != 2u || (quad && ((d | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    const uint64_t signs = UINT64_C(0x8000000080000000);
    uint64_t result[2];
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t source = vfp_get_d(c, m + r);
        result[r] = (insn & 0x80u) ? source ^ signs : source & ~signs;
    }
    /* FPAbs/FPNeg operate on raw bits, including signaling NaNs and
     * denormals. No unpacking, flushing, rounding or exception flags. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VTRN A1/T1, DDI0406C.b A8.8.420. Each operand is also a destination. */
static bool a8_neon_transpose_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xffb20080u : 0xf3b20080u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb30f90u) == prefix;
}

static arm_status_t exec_a8_neon_transpose(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u, size = (insn >> 18) & 3u;
    if (size == 3u || (quad && ((d | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    /* Identical operands are valid but produce architecturally UNKNOWN
     * register bits. Keep that unsupported case explicit after access checks. */
    if (d == m) return ARM_UNDEFINED;
    static const uint64_t odd_masks[] = {UINT64_C(0xff00ff00ff00ff00),
        UINT64_C(0xffff0000ffff0000), UINT64_C(0xffffffff00000000)};
    uint64_t odd = odd_masks[size], left[2], right[2];
    unsigned bits = 8u << size;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, d + r), b = vfp_get_d(c, m + r);
        left[r] = (a & ~odd) | ((b << bits) & odd);
        right[r] = (b & odd) | ((a >> bits) & ~odd);
    }
    for (unsigned r = 0; r <= quad; r++) {
        vfp_set_d(c, d + r, left[r]);
        vfp_set_d(c, m + r, right[r]);
    }
    return ARM_OK;
}

/* VUZP/VZIP A1/T1 (DDI0406C.b A8.8.422/423). D-sized .32 assembler
 * spellings alias VTRN.32; the actual D32 encodings here are undefined. */
static bool a8_neon_zip_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xffb20100u : 0xf3b20100u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb30f10u) == prefix;
}

static arm_status_t exec_a8_neon_zip(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u, size = (insn >> 18) & 3u;
    if (size == 3u || (!quad && size == 2u) || (quad && ((d | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    /* Valid identical operands have UNKNOWN results, as with VTRN. Check
     * availability first so a guest can still handle an access denial. */
    if (d == m) return ARM_UNDEFINED;
    unsigned words = quad + 1u, bits = 8u << size, lanes = words * 64u / bits;
    uint64_t source[4], result[4] = {0}, mask = (UINT64_C(1) << bits) - 1u;
    for (unsigned r = 0; r < words; r++) {
        source[r] = vfp_get_d(c, d + r);
        source[words + r] = vfp_get_d(c, m + r);
    }
    for (unsigned e = 0; e < 2u * lanes; e++) {
        /* Indices into concatenated A then B. ZIP alternates sources;
         * UNZIP collects the even elements followed by the odd ones. */
        unsigned from = (insn & 0x80u) ? (e % 2u) * lanes + e / 2u : 2u * (e % lanes) + e / lanes;
        uint64_t lane = (source[from * bits / 64u] >> (from * bits % 64u)) & mask;
        result[e * bits / 64u] |= lane << (e * bits % 64u);
    }
    /* Publish both complete destinations only after reading every lane.
     * Raw integer rearrangement leaves all FP and core flags untouched. */
    for (unsigned r = 0; r < words; r++) {
        vfp_set_d(c, d + r, result[r]);
        vfp_set_d(c, m + r, result[words + r]);
    }
    return ARM_OK;
}

/* One register and a modified immediate (DDI0406C.b A7.4.6): VMOV, VMVN,
 * VORR and VBIC share this allocation. Keep its reserved form checked. */
static bool a8_neon_immediate_space(const arm_cpu_t *c, uint32_t insn) {
    if (c->arch != ARM_ARCH_V7_CORTEX_A8) return false;
    return (c->cpsr & ARM_CPSR_T) ? (insn & 0xefb80090u) == 0xef800010u
                                : (insn & 0xfeb80090u) == 0xf2800010u;
}

static arm_status_t exec_a8_neon_immediate(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u), quad = (insn >> 6) & 1u;
    unsigned mode = (insn >> 8) & 15u, op = (insn >> 5) & 1u;
    uint32_t imm = (insn & 15u) | ((insn >> 12) & 0x70u) |
        ((insn >> ((c->cpsr & ARM_CPSR_T) ? 21u : 17u)) & 0x80u);
    if ((quad && (d & 1u)) || (op && mode == 15u) ||
        (!imm && ((mode >= 2u && mode <= 7u) || (mode >= 10u && mode <= 13u)))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;

    uint64_t value;
    if (mode < 8u) {
        uint32_t word = imm << ((mode >> 1) * 8u);
        value = (uint64_t)word << 32 | word;
    } else if (mode < 12u) {
        uint32_t half = imm << (((mode >> 1) & 1u) * 8u);
        value = half * UINT64_C(0x0001000100010001);
    } else if (mode < 14u) {
        uint32_t word = mode == 12u ? (imm << 8) | 0xffu : (imm << 16) | 0xffffu;
        value = (uint64_t)word << 32 | word;
    } else if (mode == 14u) {
        if (!op) value = imm * UINT64_C(0x0101010101010101);
        else {
            value = 0;
            for (unsigned b = 0; b < 8u; b++) if (imm & (1u << b)) value |= UINT64_C(0xff) << (b * 8u);
        }
    } else {
        uint32_t word = ((imm & 0x80u) << 24) | ((imm & 0x40u) ? 0x3e000000u : 0x40000000u) |
            ((imm & 0x3fu) << 19);
        value = (uint64_t)word << 32 | word;
    }
    /* Odd cmodes below 12 update the destination; other forms replace it.
     * op=1,cmode=14 expands individual bits to bytes for VMOV.I64, not VMVN. */
    bool update = mode < 12u && (mode & 1u);
    if (op && mode != 14u) value = ~value;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t result = update ? (op ? vfp_get_d(c, d + r) & value : vfp_get_d(c, d + r) | value) : value;
        vfp_set_d(c, d + r, result);
    }
    return ARM_OK;
}

/* A8.8.305: include reserved sizes in the checked allocation so encoding
 * validity precedes availability. Only size=2 (32-bit lanes) is defined. */
static bool a8_neon_integer_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xffb30600u : 0xf3b30600u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffb30e10u) == prefix;
}

static arm_status_t exec_a8_neon_integer(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    unsigned op = (insn >> 7) & 3u;
    if (((insn >> 18) & 3u) != 2u || (quad && ((d | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t result[2]; uint32_t exceptions = 0u;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t value = vfp_get_d(c, m + r);
        uint32_t lo = vfp_a8_neon_integer((uint32_t)value, op >> 1, !(op & 1u), &exceptions);
        uint32_t hi = vfp_a8_neon_integer((uint32_t)(value >> 32), op >> 1, !(op & 1u), &exceptions);
        result[r] = ((uint64_t)hi << 32) | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* VMAX/VMIN.F32 A1/T1 (DDI0406C.b A8.8.335), including reserved sz. */
static bool a8_neon_minmax_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xef000f00u : 0xf2000f00u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xff800f10u) == prefix;
}

static arm_status_t exec_a8_neon_minmax(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if ((insn & (1u << 20)) || (quad && ((d | n | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    bool minimum = (insn & (1u << 21)) != 0u;
    uint64_t result[2]; uint32_t exceptions = 0u;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r);
        uint32_t lo = vfp_a8_neon_minmax((uint32_t)a, (uint32_t)b, minimum, &exceptions);
        uint32_t hi = vfp_a8_neon_minmax((uint32_t)(a >> 32), (uint32_t)(b >> 32), minimum, &exceptions);
        result[r] = ((uint64_t)hi << 32) | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* VCGE.F32 register A2/T2 (DDI0406C.b A8.8.293), including reserved sz.
 * Integer and zero-immediate GE forms stay unsupported. */
static bool a8_neon_compare_ge_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xff000e00u : 0xf3000e00u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffa00f10u) == prefix;
}

static arm_status_t exec_a8_neon_compare_ge(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if ((insn & (1u << 20)) || (quad && ((d | n | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t result[2]; uint32_t exceptions = 0u;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r);
        uint32_t lo = vfp_a8_neon_compare_ge((uint32_t)a, (uint32_t)b, &exceptions);
        uint32_t hi = vfp_a8_neon_compare_ge((uint32_t)(a >> 32), (uint32_t)(b >> 32), &exceptions);
        result[r] = ((uint64_t)hi << 32) | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* VCEQ.F32 #0 (A8.8.292), including reserved F32 sizes. */
static bool a8_neon_compare_zero_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix=(c->cpsr&ARM_CPSR_T) ? 0xffb10500u : 0xf3b10500u;
    return c->arch==ARM_ARCH_V7_CORTEX_A8 && (insn&0xffb30f90u)==prefix;
}

static arm_status_t exec_a8_neon_compare_zero(arm_cpu_t *c, uint32_t insn) {
    unsigned d=((insn>>12)&15u)|((insn>>18)&16u),m=(insn&15u)|((insn>>1)&16u),quad=(insn>>6)&1u;
    if (((insn>>18)&3u)!=2u || (quad && ((d|m)&1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t result[2]; uint32_t exceptions=0u;
    for (unsigned r=0;r<=quad;r++) {
        uint64_t value=vfp_get_d(c,m+r);
        uint32_t lo=vfp_a8_neon_compare_zero((uint32_t)value,&exceptions);
        uint32_t hi=vfp_a8_neon_compare_zero((uint32_t)(value>>32),&exceptions);
        result[r]=((uint64_t)hi<<32)|lo;
    }
    for (unsigned r=0;r<=quad;r++) vfp_set_d(c,d+r,result[r]);
    c->vfp_fpscr|=exceptions;
    return ARM_OK;
}

/* VRECPE/VRECPS and VRSQRTE/VRSQRTS.F32 (A8.8.384/385/391/392).
 * Keep reserved sizes checked; U32 estimates remain separate. */
static bool a8_neon_recip_estimate_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix=(c->cpsr&ARM_CPSR_T) ? 0xffb30500u : 0xf3b30500u;
    return c->arch==ARM_ARCH_V7_CORTEX_A8 && (insn&0xffb30f10u)==prefix;
}

static bool a8_neon_recip_step_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix=(c->cpsr&ARM_CPSR_T) ? 0xef000f10u : 0xf2000f10u;
    return c->arch==ARM_ARCH_V7_CORTEX_A8 && (insn&0xff800f10u)==prefix;
}

static arm_status_t exec_a8_neon_reciprocal(arm_cpu_t *c, uint32_t insn, bool step) {
    unsigned d=((insn>>12)&15u)|((insn>>18)&16u),m=(insn&15u)|((insn>>1)&16u);
    unsigned n=step ? ((insn>>16)&15u)|((insn>>3)&16u) : m,quad=(insn>>6)&1u;
    if ((step ? (insn&(1u<<20))!=0u : ((insn>>18)&3u)!=2u) || (quad && ((d|n|m)&1u)))
        return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    bool root=(insn&(1u<<(step ? 21u : 7u)))!=0u;
    uint64_t result[2]; uint32_t exceptions=0u;
    for (unsigned r=0;r<=quad;r++) {
        uint64_t a=vfp_get_d(c,n+r),b=vfp_get_d(c,m+r);
        uint32_t lo,hi;
        if (step) {
            lo=root ? vfp_a8_neon_rsqrt_step((uint32_t)a,(uint32_t)b,&exceptions) :
                vfp_a8_neon_recip_step((uint32_t)a,(uint32_t)b,&exceptions);
            hi=root ? vfp_a8_neon_rsqrt_step((uint32_t)(a>>32),(uint32_t)(b>>32),&exceptions) :
                vfp_a8_neon_recip_step((uint32_t)(a>>32),(uint32_t)(b>>32),&exceptions);
        } else {
            lo=root ? vfp_a8_neon_rsqrt_estimate((uint32_t)b,&exceptions) : vfp_a8_neon_recip_estimate((uint32_t)b,&exceptions);
            hi=root ? vfp_a8_neon_rsqrt_estimate((uint32_t)(b>>32),&exceptions) : vfp_a8_neon_recip_estimate((uint32_t)(b>>32),&exceptions);
        }
        result[r]=((uint64_t)hi<<32)|lo;
    }
    for (unsigned r=0;r<=quad;r++) vfp_set_d(c,d+r,result[r]);
    c->vfp_fpscr|=exceptions;
    return ARM_OK;
}

/* VMUL.F32 A1/T1 (DDI0406C.b A8.8.351). sz=1 remains in the checked
 * allocation so an invalid encoding cannot become a lazy-enable fault. */
static bool a8_neon_multiply_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xff000d10u : 0xf3000d10u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xffa00f10u) == prefix;
}

/* A2.7 FPMul with StandardFPSCRValue: nearest-even, default NaNs, FZ on,
 * traps off. Use an exact 48-bit integer product, without host FP state. */
static uint32_t a8_neon_multiply_f32(uint32_t left, uint32_t right, uint32_t *exceptions) {
    uint32_t sign = (left ^ right) & 0x80000000u;
    uint32_t a = left & 0x7fffffffu, b = right & 0x7fffffffu;
    /* Both inputs are unpacked even when one of them is a NaN. */
    if (a && a < 0x00800000u) { *exceptions |= ARM_FPSCR_IDC; a = 0u; }
    if (b && b < 0x00800000u) { *exceptions |= ARM_FPSCR_IDC; b = 0u; }
    if (a > 0x7f800000u || b > 0x7f800000u) {
        if ((a > 0x7f800000u && !(a & 0x00400000u)) || (b > 0x7f800000u && !(b & 0x00400000u)))
            *exceptions |= ARM_FPSCR_IOC;
        return 0x7fc00000u;
    }
    if (a == 0x7f800000u || b == 0x7f800000u) {
        if (!a || !b) { *exceptions |= ARM_FPSCR_IOC; return 0x7fc00000u; }
        return sign | 0x7f800000u;
    }
    if (!a || !b) return sign;

    uint64_t product = (uint64_t)((a & 0x007fffffu) | 0x00800000u) * ((b & 0x007fffffu) | 0x00800000u);
    unsigned shift = (product & (UINT64_C(1) << 47)) ? 24u : 23u;
    int exponent = (int)(a >> 23) + (int)(b >> 23) - 127 + (shift == 24u);
    /* FZ precedes rounding, including a tiny value which would round to
     * min-normal. A flushed output sets UFC, without setting IXC. */
    if (exponent <= 0) { *exceptions |= ARM_FPSCR_UFC; return sign; }
    uint64_t significand = product >> shift;
    uint64_t tail = product & ((UINT64_C(1) << shift) - 1u), halfway = UINT64_C(1) << (shift - 1u);
    if (tail > halfway || (tail == halfway && (significand & 1u))) significand++;
    if (significand == 0x01000000u) { significand >>= 1; exponent++; }
    if (exponent >= 255) {
        *exceptions |= ARM_FPSCR_OFC | ARM_FPSCR_IXC;
        return sign | 0x7f800000u;
    }
    if (tail) *exceptions |= ARM_FPSCR_IXC;
    return sign | ((uint32_t)exponent << 23) | ((uint32_t)significand & 0x007fffffu);
}

static arm_status_t exec_a8_neon_multiply(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if ((insn & (1u << 20)) || (quad && ((d | n | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    uint64_t result[2];
    uint32_t exceptions = 0;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r);
        uint32_t lo = a8_neon_multiply_f32((uint32_t)a, (uint32_t)b, &exceptions);
        uint32_t hi = a8_neon_multiply_f32((uint32_t)(a >> 32), (uint32_t)(b >> 32), &exceptions);
        result[r] = (uint64_t)hi << 32 | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* VADD/VSUB integer A1/T1 (DDI0406C.b A8.8.282/414). All four
 * element widths wrap independently, without changing FPSCR or core flags. */
static bool a8_neon_int_addsub_space(const arm_cpu_t *c, uint32_t insn) {
    bool thumb = (c->cpsr & ARM_CPSR_T) != 0u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 &&
        (insn & (thumb ? 0xef800f10u : 0xfe800f10u)) == (thumb ? 0xef000800u : 0xf2000800u);
}

static arm_status_t exec_a8_neon_int_addsub(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if (quad && ((d | n | m) & 1u)) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    unsigned bits = 8u << ((insn >> 20) & 3u);
    uint64_t mask = bits == 64u ? UINT64_MAX : (UINT64_C(1) << bits) - 1u;
    bool subtract = (insn & (1u << ((c->cpsr & ARM_CPSR_T) ? 28u : 24u))) != 0u;
    uint64_t result[2] = {0u, 0u};
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t left = vfp_get_d(c, n + r), right = vfp_get_d(c, m + r);
        for (unsigned shift = 0; shift < 64u; shift += bits) {
            uint64_t a = (left >> shift) & mask, b = (right >> shift) & mask;
            result[r] |= ((subtract ? a - b : a + b) & mask) << shift;
        }
    }
    /* Sources may alias either destination half; finish all reads first. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VSHL immediate / VSHR (DDI0406C.b A8.8.395/398). L:imm6=0000xxx
 * belongs to modified immediates, not this allocation. */
static bool a8_neon_shift_imm_space(const arm_cpu_t *c, uint32_t insn) {
    if (c->arch != ARM_ARCH_V7_CORTEX_A8 || !(insn & 0x00380080u)) return false;
    bool thumb = (c->cpsr & ARM_CPSR_T) != 0u;
    return (insn & 0xff800f10u) == (thumb ? 0xef800510u : 0xf2800510u) ||
        (insn & (thumb ? 0xef800f10u : 0xfe800f10u)) == (thumb ? 0xef800010u : 0xf2800010u);
}

static arm_status_t exec_a8_neon_shift_imm(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if (quad && ((d | m) & 1u)) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    unsigned imm = (insn >> 16) & 63u;
    unsigned bits = (insn & 0x80u) ? 64u : (imm & 32u) ? 32u : (imm & 16u) ? 16u : 8u;
    bool right = !(insn & 0x500u);
    bool unsigned_right = (insn & (1u << ((c->cpsr & ARM_CPSR_T) ? 28u : 24u))) != 0u;
    unsigned amount = right ? (bits == 64u ? 64u : 2u * bits) - imm : imm - (bits == 64u ? 0u : bits);
    uint64_t mask = bits == 64u ? UINT64_MAX : (UINT64_C(1) << bits) - 1u;
    uint64_t result[2] = {0u, 0u};
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t input = vfp_get_d(c, m + r);
        for (unsigned at = 0; at < 64u; at += bits) {
            uint64_t value = (input >> at) & mask, shifted;
            if (!right) shifted = (value << amount) & mask;
            else {
                shifted = amount == 64u ? 0u : value >> amount;
                if (!unsigned_right && (value & (UINT64_C(1) << (bits - 1u))))
                    shifted |= amount == 64u ? mask : mask ^ (mask >> amount);
            }
            result[r] |= shifted << at;
        }
    }
    /* Preserve source halves until every result is staged, including aliases. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    return ARM_OK;
}

/* VADD/VSUB.F32 A1/T1 (DDI0406C.b A8.8.283/415), including reserved sz. */
static bool a8_neon_add_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xef000d00u : 0xf2000d00u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xff800f10u) == prefix;
}

static uint32_t a8_neon_shift_right_jam(uint32_t value, unsigned distance) {
    if (!distance) return value;
    if (distance >= 32u) return value != 0u;
    return (value >> distance) | ((value & ((1u << distance) - 1u)) != 0u);
}

/* Standard NEON FPAdd/FPSub: keep guard/round/sticky bits during alignment,
 * then normalize and round once. FPSCR controls and host FP are not used. */
static uint32_t a8_neon_add_f32(uint32_t left, uint32_t right, bool subtract, uint32_t *exceptions) {
    if (subtract) right ^= 0x80000000u;
    uint32_t a = left & 0x7fffffffu, b = right & 0x7fffffffu;
    uint32_t sign_a = left & 0x80000000u, sign_b = right & 0x80000000u;
    if (a && a < 0x00800000u) { *exceptions |= ARM_FPSCR_IDC; a = 0u; }
    if (b && b < 0x00800000u) { *exceptions |= ARM_FPSCR_IDC; b = 0u; }
    if (a > 0x7f800000u || b > 0x7f800000u) {
        if ((a > 0x7f800000u && !(a & 0x00400000u)) || (b > 0x7f800000u && !(b & 0x00400000u)))
            *exceptions |= ARM_FPSCR_IOC;
        return 0x7fc00000u;
    }
    if (a == 0x7f800000u || b == 0x7f800000u) {
        if (a == b && sign_a != sign_b) { *exceptions |= ARM_FPSCR_IOC; return 0x7fc00000u; }
        return a == 0x7f800000u ? sign_a | a : sign_b | b;
    }
    if (!a && !b) return sign_a & sign_b;
    if (!a) return sign_b | b;
    if (!b) return sign_a | a;
    if (a < b) {
        uint32_t swap = a; a = b; b = swap;
        swap = sign_a; sign_a = sign_b; sign_b = swap;
    }
    int exponent = (int)(a >> 23);
    unsigned distance = (a >> 23) - (b >> 23);
    uint32_t significand = ((a & 0x007fffffu) | 0x00800000u) << 3;
    uint32_t smaller = a8_neon_shift_right_jam(((b & 0x007fffffu) | 0x00800000u) << 3, distance);
    if (sign_a == sign_b) {
        significand += smaller;
        if (significand & 0x08000000u) { significand = a8_neon_shift_right_jam(significand, 1u); exponent++; }
    } else {
        significand -= smaller;
        if (!significand) return 0u; /* exact cancellation under nearest-even */
        while (!(significand & 0x04000000u)) { significand <<= 1; exponent--; }
    }
    if (exponent <= 0) { *exceptions |= ARM_FPSCR_UFC; return sign_a; }
    unsigned tail = significand & 7u;
    significand >>= 3;
    if (tail > 4u || (tail == 4u && (significand & 1u))) significand++;
    if (significand == 0x01000000u) { significand >>= 1; exponent++; }
    if (exponent >= 255) {
        *exceptions |= ARM_FPSCR_OFC | ARM_FPSCR_IXC;
        return sign_a | 0x7f800000u;
    }
    if (tail) *exceptions |= ARM_FPSCR_IXC;
    return sign_a | ((uint32_t)exponent << 23) | (significand & 0x007fffffu);
}

static arm_status_t exec_a8_neon_add(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if ((insn & (1u << 20)) || (quad && ((d | n | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    bool subtract = (insn & (1u << 21)) != 0u;
    uint64_t result[2];
    uint32_t exceptions = 0;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r);
        uint32_t lo = a8_neon_add_f32((uint32_t)a, (uint32_t)b, subtract, &exceptions);
        uint32_t hi = a8_neon_add_f32((uint32_t)(a >> 32), (uint32_t)(b >> 32), subtract, &exceptions);
        result[r] = (uint64_t)hi << 32 | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* VMLA/VMLS.F32 A1/T1 (DDI0406C.b A8.8.337), including reserved sz. */
static bool a8_neon_macc_space(const arm_cpu_t *c, uint32_t insn) {
    uint32_t prefix = (c->cpsr & ARM_CPSR_T) ? 0xef000d10u : 0xf2000d10u;
    return c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xff800f10u) == prefix;
}

static arm_status_t exec_a8_neon_macc(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = (insn & 15u) | ((insn >> 1) & 16u), quad = (insn >> 6) & 1u;
    if ((insn & (1u << 20)) || (quad && ((d | n | m) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    bool subtract = (insn & (1u << 21)) != 0u;
    uint64_t result[2]; uint32_t exceptions = 0u;
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r), b = vfp_get_d(c, m + r), accumulator = vfp_get_d(c, d + r);
        /* The product is rounded/flushed first. VMLS negates that rounded
         * product before the separately rounded sum; this is not FMA. */
        uint32_t lo = a8_neon_multiply_f32((uint32_t)a, (uint32_t)b, &exceptions);
        uint32_t hi = a8_neon_multiply_f32((uint32_t)(a >> 32), (uint32_t)(b >> 32), &exceptions);
        lo = a8_neon_add_f32((uint32_t)accumulator, lo, subtract, &exceptions);
        hi = a8_neon_add_f32((uint32_t)(accumulator >> 32), hi, subtract, &exceptions);
        result[r] = (uint64_t)hi << 32 | lo;
    }
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* F32 VMUL/VMLA/VMLS by scalar (DDI0406C.b A8.8.338/352). Size=3
 * belongs to related allocations, including VEXT; leave it to their decoders.
 * Size=0/1 remains checked so invalid F32 does not become a lazy fault. */
static bool a8_neon_by_scalar_space(const arm_cpu_t *c, uint32_t insn) {
    if (c->arch != ARM_ARCH_V7_CORTEX_A8 || (insn & 0x00300000u) == 0x00300000u) return false;
    bool thumb = (c->cpsr & ARM_CPSR_T) != 0u;
    uint32_t fixed = insn & (thumb ? 0xef800f50u : 0xfe800f50u);
    uint32_t prefix = thumb ? 0xef800140u : 0xf2800140u;
    return fixed == prefix || fixed == (prefix | 0x400u) || fixed == (prefix | 0x800u);
}

static arm_status_t exec_a8_neon_by_scalar(arm_cpu_t *c, uint32_t insn) {
    unsigned d = ((insn >> 12) & 15u) | ((insn >> 18) & 16u);
    unsigned n = ((insn >> 16) & 15u) | ((insn >> 3) & 16u);
    unsigned m = insn & 15u, index = (insn >> 5) & 1u;
    unsigned quad = (insn >> ((c->cpsr & ARM_CPSR_T) ? 28u : 24u)) & 1u;
    if (((insn >> 20) & 3u) != 2u || (quad && ((d | n) & 1u))) return ARM_UNDEFINED;
    if (!vfp_cpacr_permits(c) || !vfp_enabled(c)) return ARM_GUEST_UNDEFINED;
    bool accumulate = !(insn & 0x800u), subtract = (insn & 0x400u) != 0u;
    uint32_t scalar = (uint32_t)(vfp_get_d(c, m) >> (32u * index)), exceptions = 0u;
    uint64_t result[2];
    for (unsigned r = 0; r <= quad; r++) {
        uint64_t a = vfp_get_d(c, n + r);
        uint32_t lo = a8_neon_multiply_f32((uint32_t)a, scalar, &exceptions);
        uint32_t hi = a8_neon_multiply_f32((uint32_t)(a >> 32), scalar, &exceptions);
        if (accumulate) {
            uint64_t accumulator = vfp_get_d(c, d + r);
            lo = a8_neon_add_f32((uint32_t)accumulator, lo, subtract, &exceptions);
            hi = a8_neon_add_f32((uint32_t)(accumulator >> 32), hi, subtract, &exceptions);
        }
        result[r] = (uint64_t)hi << 32 | lo;
    }
    /* A destination may overlap the scalar or either half of Qn. All reads
     * and separately rounded products/sums precede the first register write. */
    for (unsigned r = 0; r <= quad; r++) vfp_set_d(c, d + r, result[r]);
    c->vfp_fpscr |= exceptions;
    return ARM_OK;
}

/* vfp_cpacr_permits() and vfp_enabled() live in vfp.c (declared in vfp.h):
 * they are half of the availability gate the VFP unit itself applies, and one
 * copy of that rule is the only safe number of copies.
 *
 * True only for the lazy-enable case described above. */
static bool vfp_lazy_enable_trap(const arm_cpu_t *c, uint32_t insn) {
    /* A8 SIMD data operations use checked access returns. The legacy broad
     * A32 SIMD mask must not turn an unsupported neighboring allocation into
     * a guest-enable retry just because CPACR/FPEXC currently denies access. */
    if (c->arch == ARM_ARCH_V7_CORTEX_A8 && !(c->cpsr & ARM_CPSR_T) &&
        (insn & 0xfe000000u) == 0xf2000000u) return false;
    /* Checked A8 operations report every actual access denial explicitly as
     * ARM_GUEST_UNDEFINED. An unsupported ID or invalid encoding is still
     * a capability stop when EN=0, not a fault the guest can fix by enabling. */
    if (a8_neon_single_elements_space(c, insn) || a8_neon_pairs_space(c, insn) || a8_neon_lane_space(c, insn) ||
        a8_neon_replicate_space(c, insn) || a8_neon_bitwise_space(c, insn) ||
        a8_neon_immediate_space(c, insn) || a8_neon_multiply_space(c, insn) || a8_neon_add_space(c, insn) ||
        a8_neon_int_addsub_space(c, insn) || a8_neon_shift_imm_space(c, insn) ||
        a8_neon_extract_space(c, insn) || a8_neon_sign_space(c, insn) || a8_neon_transpose_space(c, insn) ||
        a8_neon_zip_space(c, insn) || a8_neon_macc_space(c, insn) || a8_neon_by_scalar_space(c, insn) || a8_neon_integer_space(c, insn) ||
        a8_neon_minmax_space(c, insn) || a8_neon_compare_ge_space(c, insn) || a8_neon_compare_zero_space(c, insn) ||
        a8_neon_recip_estimate_space(c, insn) || a8_neon_recip_step_space(c, insn)) return false;
    if (c->arch == ARM_ARCH_V7_CORTEX_A8 &&
        (vfp_is_system_transfer(insn) || vfp_is_core_transfer(insn) ||
         vfp_is_memory_transfer(insn) || vfp_is_bitwise_data(insn) || vfp_is_compare_data(insn) ||
         vfp_is_add_sub_data(insn) || vfp_is_multiply_data(insn) || vfp_is_divide_data(insn) || vfp_is_sqrt_data(insn) ||
         vfp_is_precision_data(insn) || vfp_is_integer_data(insn) || vfp_is_macc_data(insn))) return false;
    if (!insn_is_vfp_space(insn)) return false;
    return !vfp_cpacr_permits(c) || !vfp_enabled(c);
}

/*
 * Enter the guest's Undefined handler after a defined access denial. Other
 * unimplemented encodings stop the emulator. DDI0406C.b B1.9.2 saves fault
 * PC+2 in Thumb, even for a 32-bit instruction, or PC+4 in ARM. The handler
 * subtracts that offset to retry with the original CPSR/IT state from SPSR.
 * take_exception preserves that state before clearing T/IT and setting I;
 * Undefined does not set A. ARM1176's lazy-enable path remains ARM-only.
 */
static arm_status_t take_undefined_instruction(arm_cpu_t *c, uint32_t pc) {
    uint32_t vec;
    uint32_t link = pc + ((c->cpsr & ARM_CPSR_T) ? 2u : 4u);
    take_exception(c, ARM_VEC_UNDEFINED, ARM_MODE_UND, link, false, &vec);
    c->r[15] = vec;
    return ARM_OK;
}

static arm_status_t undefined_instruction(arm_cpu_t *c, uint32_t pc,
                                          uint32_t insn) {
    if (!vfp_lazy_enable_trap(c, insn)) return ARM_UNDEFINED;
    return take_undefined_instruction(c, pc);
}

static arm_status_t exec_a8_wfi(arm_cpu_t *c) {
    if (c->arch != ARM_ARCH_V7_CORTEX_A8) return ARM_UNDEFINED;
    /* DDI0406C.b B1.8.14: User may wait, and pending physical interrupts
     * wake regardless of CPSR masks. DDI0344K 3.2.26 makes ACTLR.WFINOP
     * bypass the wait. The synchronous hook leaves retirement/interrupt
     * entry to the caller and the next step; no hidden suspended CPU state.
     * Without a progressing platform hook, early completion is permitted. */
    if (!(c->cp15.actlr & (1u << 8)) && !c->irq_line && !c->fiq_line &&
        c->bus && c->bus->wait_for_interrupt)
        (void)c->bus->wait_for_interrupt(c->bus->ctx);
    return ARM_OK;
}

/*
 * CP15 access via MCR (write) / MRC (read).
 *
 * Cortex-A8 checks selectors, permissions and implemented control fields before
 * using the shared storage. The legacy profiles retain their historical
 * register behavior, including zero/ignored accesses to unmodeled banks.
 * Cache maintenance completes synchronously on coherent memory; TLB operations
 * invalidate the software translation cache.
 */
static arm_status_t exec_coprocessor(arm_cpu_t *c, uint32_t pc, uint32_t insn) {
    unsigned cp   = (insn >> 8)  & 0xfu;

    /*
     * Keep the legacy debug probe behavior local to its original profiles.
     * No Cortex-A8 CP14 register bank is modeled. Refuse A32 transfers just
     * as the Thumb decoder does, before publishing a read or losing a write.
     */
    if (cp == 14) {
        if (c->arch == ARM_ARCH_V7_CORTEX_A8) return ARM_UNDEFINED;
        /* Every CP14 register on this part is privileged-access-only, and with
         * the debug unit absent there is nothing here for a user process at
         * all. Answering zeros to unprivileged code would be inventing a
         * permission the hardware does not grant. */
        if (!cpu_is_priv(c)) return ARM_UNDEFINED;
        if ((insn >> 20) & 1u) c->r[(insn >> 12) & 0xfu] = 0;  /* MRC reads 0 */
        return ARM_OK;                                          /* MCR ignored */
    }
    /*
     * CP10/CP11 are the VFP11 coprocessor; this is its MCR/MRC form (VMOV to
     * and from a core register, and VMRS/VMSR). The whole unit — availability,
     * the register file and every instruction — is core/src/arm/vfp.c.
     *
     * Note that ARM_UNDEFINED is not necessarily fatal on this path: arm_step
     * routes it through undefined_instruction(), which vectors the guest when
     * — and only when — the access is one VFP itself is currently refusing.
     */
    if (cp == 10 || cp == 11) return vfp_execute(c, pc, insn, &g_vfp_bus);

    if (cp != 15) return ARM_UNDEFINED;         /* CP10/11/14/15 only */

    bool     load = (insn >> 20) & 1u;          /* 1 = MRC (read), 0 = MCR */
    unsigned opc1 = (insn >> 21) & 7u;
    unsigned crn  = (insn >> 16) & 0xfu;
    unsigned rd   = (insn >> 12) & 0xfu;
    unsigned opc2 = (insn >> 5)  & 7u;
    unsigned crm  = insn & 0xfu;
    arm_cp15_t *p = &c->cp15;

    if (c->arch == ARM_ARCH_V7_CORTEX_A8) {
        /* System-register rules qualify the generic MRC description:
         * both MRC CP15 to APSR and MCR CP15 from PC are unpredictable
         * (DDI0406C.b B3.15.2). Refuse before changing flags or registers. */
        if (rd == 15u) return ARM_UNDEFINED;
        if (opc1==0u && crn==7u && ((crm==4u && opc2==0u) ||
                                  (!load && crm==8u && opc2<=3u))) {
            /* DDI0344K 3.2.41/table3-78/79: current Secure-state ATS and PAR.
             * An ATS permission/translation fault reports in PAR without
             * taking an exception or changing the ordinary fault registers. */
            if (!cpu_is_priv(c)) return ARM_UNDEFINED;
            if (crm==4u) {
                if (load) c->r[rd]=c->a8_par;
                else {
                    uint32_t value=c->r[rd];
                    /* Refuse nonzero reserved/unused bits; preserve all RW
                     * fields for context switches, including the F bit. */
                    uint32_t mask=(value&1u) ? 0x7fu : 0xfffff2feu;
                    if (value&~mask) return ARM_UNDEFINED;
                    c->a8_par=value;
                }
            } else {
                uint32_t pa; uint16_t attributes;
                uint32_t fsr=arm_mmu_translate_par(c,c->r[rd],
                    (opc2&1u) ? ARM_ACCESS_WRITE : ARM_ACCESS_READ,(opc2&2u)==0u,&pa,&attributes);
                /* The enclosing instruction's checked-bus path halts without
                 * retirement. A missing host capability is not an abort. */
                if (fsr==ARM_MMU_BUS_FAILURE) return ARM_OK;
                if (fsr) c->a8_par=((fsr&15u)<<1)|((fsr&0x400u)>>5)|((fsr&0x1000u)>>6)|1u;
                else {
                    if (attributes==ARM_PAR_UNIMPLEMENTED) return ARM_UNDEFINED;
                    c->a8_par=(pa&((attributes&2u) ? 0xff000000u : 0xfffff000u))|attributes;
                }
            }
            return ARM_OK;
        }
        if (crn == 0u && c->a8_config.revision == ARM_A8_R3P2) {
            /* DDI0344K 3.2.2-6/21/23/24. These are an explicitly selected
             * generic implementation, never an inferred S5L8920 identity.
             * Unknown selectors still stop before the legacy CP15 path. */
            if (!cpu_is_priv(c) || crm != 0u) return ARM_UNDEFINED;
            if (opc1 == 2u && opc2 == 0u) {
                if (load) c->r[rd] = c->a8_csselr;
                else {
                    if (c->r[rd] & ~15u) return ARM_UNDEFINED; /* UNP/SBZ */
                    c->a8_csselr = c->r[rd];
                }
                return ARM_OK;
            }
            if (!load) return ARM_UNDEFINED;
            uint32_t value;
            if (opc1 == 0u) {
                switch (opc2) {
                case 1u: value = 0x82048004u; break; /* CTR */
                case 2u: case 5u: value = 0u; break; /* No TCM; uniprocessor */
                case 3u: value = 0x00202001u; break; /* TLBTR */
                default: value = 0x413fc082u; break; /* MIDR and 4/6/7 aliases */
                }
            } else if (opc1 == 1u && opc2 == 1u) {
                value = c->a8_config.l2_kib ? 0x0a000023u : 0x0a000003u;
            } else if (opc1 == 1u && opc2 == 0u) {
                /* Table3-42: 64-byte lines, 4-way L1 and 8-way L2. Sizes
                 * are reset-validated. Reserved low CSSELR selections have
                 * the explicitly documented zero CCSIDR encoding. */
                unsigned sel = c->a8_csselr;
                if (sel < 2u) {
                    uint32_t kib = sel ? c->a8_config.l1_instruction_kib : c->a8_config.l1_data_kib;
                    value = (sel ? 0x2000001au : 0xe000001au) | ((kib * 4u - 1u) << 13);
                } else if (sel == 2u) {
                    uint32_t kib = c->a8_config.l2_kib;
                    value = kib ? 0xf000003au | ((kib * 2u - 1u) << 13) : 0xf0000000u;
                } else value = 0u;
            } else return ARM_UNDEFINED; /* Including board SILICONID input. */
            c->r[rd] = value;
            return ARM_OK;
        }
        if (opc1 == 1u && crn == 9u && crm == 0u && opc2 == 2u) {
            /* DDI0344K 3.2.55: L2ACTLR is privileged R/W in Secure state.
             * This profile stays in the Secure reset state: SCR, SMC and
             * Monitor-mode transitions remain unsupported and refused.
             * Reserved bits are UNP/SBZP; refuse a nonzero reserved write.
             * No parity/ECC RAM is configured, so bit21 cannot be set.
             * Other fields control cache timing/allocation; synchronous,
             * coherent memory needs no extra queued work or TLB flush. */
            if (!cpu_is_priv(c)) return ARM_UNDEFINED;
            if (load) {
                c->r[rd] = c->a8_l2actlr;
            } else {
                uint32_t v = c->r[rd];
                if (v & ~0x3be101cfu) return ARM_UNDEFINED;
                c->a8_l2actlr = v & ~0x00200000u;
            }
            return ARM_OK;
        }
        /* DDI0344K table3-3 and 3.2.40/41/73: check the full selector
         * before entering the legacy register storage below. Unimplemented
         * identity/cache-size, other-state translation, debug/performance and
         * security banks must not alias ARM1176 registers or return zero.
         * Register bit fields and reset signals still need their own audit. */
        if (opc1 != 0u) return ARM_UNDEFINED;
        bool data_register = crm == 0u &&
            (((crn == 1u || crn == 2u) && opc2 <= 2u) ||
             (crn == 3u && opc2 == 0u) || (crn == 5u && opc2 <= 1u) ||
             (crn == 6u && (opc2 == 0u || opc2 == 2u)) || (crn == 13u && opc2 <= 4u));
        bool barrier = !load && crn == 7u &&
            ((crm == 5u && opc2 == 4u) || (crm == 10u && (opc2 == 4u || opc2 == 5u)));
        bool cache = !load && crn == 7u &&
            ((crm == 0u && opc2 == 4u) ||
             (crm == 5u && (opc2 <= 1u || opc2 == 4u || opc2 >= 6u)) ||
             ((crm == 6u || crm == 10u || crm == 14u) && (opc2 == 1u || opc2 == 2u)) ||
             (crm == 11u && opc2 == 1u) || barrier);
        bool tlb = !load && crn == 8u && crm >= 5u && crm <= 7u && opc2 <= 2u;
        bool user_thread = crn == 13u && crm == 0u && (opc2 == 2u || (load && opc2 == 3u));
        if (!(data_register || cache || tlb) || (!cpu_is_priv(c) && !(barrier || user_thread)))
            return ARM_UNDEFINED;
        /* Cortex-A8 defines the old CP15 WFI encoding as a NOP (3.1).
         * Only the separate WFI instruction may invoke a wait operation. */
        if (cache && crm == 0u) return ARM_OK;
    }

    /*
     * ARM1176JZ-S TRM (DDI0333H) 3.2.22:
     *
     *   MCR p15,0,<Rd>,c7,c0,4      Wait For Interrupt
     *
     * Opcode_1 is zero, the VALUE supplied through Rd is SBZ, and the operation
     * is privileged-only.  Rd is not fixed to r0: shipping XNU's _cpu_idle
     * explicitly clears r2 and emits 0xEE072F90.  It stops following execution
     * until IRQ/FIQ (masked or unmasked), external abort, debug, or reset. This
     * emulator currently has only modeled IRQ/FIQ wake sources, exposed
     * through the optional platform callback.
     * Calling it synchronously is important: when it returns, the MCR can
     * finish normally, so the next arm_step samples the newly asserted line
     * at PC+4 and constructs the architected MCR+8 interrupt return link.
     *
     * A flat CPU harness has no clocked platform and therefore no callback.
     * Preserve its old accepted-no-op behavior rather than blocking the host.
     */
    bool wfi = !load && opc1 == 0u && crn == 7u &&
               opc2 == 4u && crm == 0u;
    if (wfi) {
        if (!cpu_is_priv(c)) return ARM_UNDEFINED;
        /* DDI0333H specifies the transferred value as SBZ.  Rejecting a
         * non-zero value is fail-closed; silently treating it as a wait could
         * park a guest on an encoding whose behavior is not defined. */
        if (reg_read(c, pc, rd) != 0u) return ARM_UNDEFINED;
        if (c->bus && c->bus->wait_for_interrupt)
            (void)c->bus->wait_for_interrupt(c->bus->ctx);
        return ARM_OK;
    }

    /*
     * CP15 is privileged. The ARM1176JZF-S (ARM DDI 0301H, table 3-3) grants
     * User mode exactly three things:
     *
     *   c7   the memory barriers and the cache-maintenance-by-MVA operations —
     *        harmless, and no-ops here because there are no caches to manage;
     *   c13,c0,2  TPIDRURW, read/write — the user-mode thread-ID scratch word;
     *   c13,c0,3  TPIDRURO, READ only — where XNU parks cthread_self. This is
     *        not hypothetical: _thread_set_cthread_self (0xc0061da0) writes it
     *        with "MCR p15,0,r0,c13,c0,3", and libSystem's pthread_self reads
     *        it back from User mode on every lock.
     *
     * Everything else — SCTLR, TTBR0/TTBR1, TTBCR, DACR, the fault registers,
     * FCSEIDR, CONTEXTIDR, TPIDRPRW — is UNDEFINED from User mode. That is not
     * pedantry: without this check a user process can point TTBR0 at a page
     * table it wrote itself, clear SCTLR.M outright, or make DACR name every
     * domain a manager, and our translation layer would obey. This is the same
     * shape of hole as CPS-in-User-mode: unreachable for the whole kernel-only
     * boot, live from the first instruction launchd executes.
     */
    if (!cpu_is_priv(c)) {
        bool allowed = (crn == 7)
                    || (crn == 13 && crm == 0 && opc2 == 2)
                    || (crn == 13 && crm == 0 && opc2 == 3 && load);
        if (!allowed) return ARM_UNDEFINED;
    }

    if (load) {
        uint32_t v = 0;
        switch (crn) {
            case 0: {
                /* CRm selects which identity bank; opc2 the register in it. */
                static const uint32_t id_crm1[8] = {   /* feature registers  */
                    ARM1176_ID_PFR0,  ARM1176_ID_PFR1,
                    ARM1176_ID_DFR0,  ARM1176_ID_AFR0,
                    ARM1176_ID_MMFR0, ARM1176_ID_MMFR1,
                    ARM1176_ID_MMFR2, ARM1176_ID_MMFR3,
                };
                static const uint32_t id_crm2[8] = {   /* ISA attributes     */
                    ARM1176_ID_ISAR0, ARM1176_ID_ISAR1,
                    ARM1176_ID_ISAR2, ARM1176_ID_ISAR3,
                    ARM1176_ID_ISAR4, ARM1176_ID_ISAR5, 0, 0,
                };
                if (crm == 0) {
                    if (opc2 == 0) v = ARM1176_MIDR;
                    else if (opc2 == 1) v = ARM1176_CACHE_TYPE;
                } else if (crm == 1) {
                    v = id_crm1[opc2];
                } else if (crm == 2) {
                    v = id_crm2[opc2];
                }
                break;
            }
            case 1:
                /* Gate CP15 c1 on CRm==0, as c2 is gated below. On the
                 * ARM1176JZF-S CRm==1 is the TrustZone bank — Secure
                 * Configuration, Secure Debug Enable, Non-Secure Access
                 * Control — which this core does not model. Switching on CRn
                 * alone aliased that whole bank onto SCTLR/ACTLR/CPACR. */
                if (crm == 0) {
                    if (opc2 == 0) v = p->sctlr; else if (opc2 == 1) v = p->actlr;
                    else if (opc2 == 2) v = p->cpacr;
                }
                break;
            case 2:
                if (crm == 0) {
                    if (opc2 == 0) v = p->ttbr0; else if (opc2 == 1) v = p->ttbr1;
                    else if (opc2 == 2) v = p->ttbcr;
                }
                break;
            case 3:  v = p->dacr; break;
            case 5:  v = (opc2 == 1) ? p->ifsr : p->dfsr; break;
            case 6:  v = (opc2 == 2) ? p->ifar : p->dfar; break;
            case 13:
                switch (opc2) {
                    case 1:  v = p->context_id; break;
                    case 2:  v = p->tpidrurw;   break;
                    case 3:  v = p->tpidruro;   break;
                    case 4:  v = p->tpidrprw;   break;
                    default: v = p->fcse_pid;   break;
                }
                break;
            default: v = 0; break;              /* unmodelled: reads as zero */
        }
        c->r[rd] = v;
    } else {
        uint32_t v = reg_read(c, pc, rd);
        switch (crn) {
            case 1:
                /* Gate CP15 c1 on CRm==0, as c2 is gated below. Ungated, an
                 * MCR p15,0,Rd,c1,c1,0 aimed at the unmodelled TrustZone bank
                 * would overwrite SCTLR wholesale — and clearing SCTLR.U
                 * switches the whole machine from the ARMv6 unaligned model to
                 * the legacy align-down-and-rotate one, which corrupts loaded
                 * data instead of faulting. */
                if (crm == 0) {
                    if (opc2 == 0) {
                        if (c->arch == ARM_ARCH_V7_CORTEX_A8) {
                            /* DDI0344K 3.2.25: required RAO/SBOP bits and
                             * reserved SBZP bits cannot be repurposed. Refuse
                             * violations, and TE/TRE/EE whose execution/table
                             * semantics are not implemented. NMFI and the
                             * absent VE/FI/HA/RR controls ignore writes.
                             * Selected reset inputs keep them all zero. */
                            const uint32_t fixed = 0x00c50078u;
                            if ((v & fixed) != fixed || (v & (0x84188780u | 0x52000000u)))
                                return ARM_UNDEFINED;
                            v = fixed | (v & 0x20003807u); /* AFE, V/I/Z, C/A/M */
                        }
                        p->sctlr = v;
                        arm_mmu_tlb_flush(c);
                    }
                    else if (opc2 == 1) {
                        if (c->arch == ARM_ARCH_V7_CORTEX_A8) {
                            /* DDI0344K 3.2.26: bits29:21 and bit2 are
                             * reserved. Bits31:30 monitor reset inputs and
                             * ignore writes; the selected inputs are low.
                             * WFINOP controls the platform wait hook. Other
                             * defined fields configure cache/pipeline timing
                             * on this synchronous, coherent memory model. */
                            if (v & 0x3fe00004u) return ARM_UNDEFINED;
                            v &= 0x001ffffbu;
                        }
                        p->actlr = v;
                    }
                    else if (opc2 == 2) {
                        if (c->arch == ARM_ARCH_V7_CORTEX_A8) {
                            /* DDI0344K 3.2.27 and DDI0406C.b B4.1.40:
                             * absent coprocessor fields and unsupported
                             * ASEDIS/D32DIS/TRCDIS controls are RAZ/WI.
                             * Bit29 is reserved. Refuse unpredictable FP
                             * permission pairs before changing availability. */
                            unsigned cp10 = (v >> 20) & 3u;
                            unsigned cp11 = (v >> 22) & 3u;
                            if ((v & (1u << 29)) || cp10 == 2u || cp10 != cp11)
                                return ARM_UNDEFINED;
                            v &= 0x00f00000u;
                        }
                        p->cpacr = v;
                    }
                }
                break;
            case 2:
                /* ARM1176 TTBCR keeps PD1[5], PD0[4], and N[2:0]. Bit 3 and
                 * bits [31:6] are SBZ/UNP and do not read back. PD0/PD1 are
                 * architecturally visible: they suppress a table walk and
                 * force a section translation fault on a TLB miss. */
                if (crm == 0) {
                    if (opc2 == 0) p->ttbr0 = v; else if (opc2 == 1) p->ttbr1 = v;
                    else if (opc2 == 2) p->ttbcr = v & 0x37u;
                    /* Any of the three re-points or re-splits the walk. This is
                     * the one that matters most in practice: pmap_switch loads
                     * a new user pmap into TTBR0 on every context switch. */
                    arm_mmu_tlb_flush(c);
                }
                break;
            case 3:  p->dacr = v; arm_mmu_tlb_flush(c); break;
            case 5:  if (opc2 == 1) p->ifsr = v; else p->dfsr = v; break;
            case 6:  if (opc2 == 2) p->ifar = v; else p->dfar = v; break;
            case 7:  break;                     /* cache maintenance: no-op */
            /*
             * TLB maintenance. This was a documented no-op for as long as
             * there was no TLB to maintain; now it is the architecture's own
             * hook and the guest is already obliged to use it. Every c8
             * operation -- invalidate all, by MVA, by ASID, D-side, I-side --
             * is honoured as a full flush. Over-flushing is always correct.
             */
            case 8:  arm_mmu_tlb_flush(c); break;
            case 13:
                switch (opc2) {
                    /* The ASID. Translations cached under the old one may not
                     * answer for the new address space. */
                    case 1:  p->context_id = v; arm_mmu_tlb_flush(c); break;
                    case 2:  p->tpidrurw   = v; break;
                    case 3:  p->tpidruro   = v; break;
                    case 4:  p->tpidrprw   = v; break;
                    default: p->fcse_pid   = v; break;
                }
                break;
            default: break;                     /* unmodelled: ignored      */
        }
    }
    return ARM_OK;
}

void arm_reset(arm_cpu_t *cpu, const arm_bus_t *bus) {
    (void)arm_reset_profile(cpu, bus, ARM_ARCH_V6_ARM1176);
}

bool arm_reset_profile(arm_cpu_t *cpu, const arm_bus_t *bus, arm_arch_t arch) {
    if (!cpu || !arm_arch_is_valid(arch)) return false;
    cpu->arch = arch;
    for (int i = 0; i < 16; i++) cpu->r[i] = 0;
    for (int i = 0; i < ARM_BANK_COUNT; i++) {
        cpu->spsr[i] = 0; cpu->bank_r13[i] = 0; cpu->bank_r14[i] = 0;
    }
    for (int i = 0; i < 5; i++) { cpu->fiq_r8_12[i] = 0; cpu->usr_r8_12[i] = 0; }
    { arm_cp15_t z = {0}; cpu->cp15 = z; }   /* MMU off, low vectors */
    /* Cortex-A8 reset configuration: CFGTE, CFGEND0, CFGNMFI and VINITHI
     * low. The non-configurable SCTLR fields still read their defined ones. */
    if (arch == ARM_ARCH_V7_CORTEX_A8) {
        cpu->cp15.sctlr = 0x00c50078u;
        /* L1RSTDISABLE/L2RSTDISABLE low; L2EN resets set (3.2.26). */
        cpu->cp15.actlr = 2u;
    }
    cpu->a8_l2actlr = arch == ARM_ARCH_V7_CORTEX_A8 ? 0x42u : 0u;
    memset(&cpu->a8_config, 0, sizeof cpu->a8_config);
    cpu->a8_csselr = 0u;
    cpu->a8_par = 0u; /* Architecturally UNKNOWN reset value, chosen zero. */
    /*
     * Generation 1, never 0. Entries carry the generation they were filled in
     * and a hit needs a match; a zeroed cpu has every entry at 0, so starting
     * the counter at 0 would make an empty table read as 4096 valid entries
     * mapping virtual 0. Reset already zeroes the table, so this alone makes
     * it empty.
     */
    memset(cpu->tlb, 0, sizeof cpu->tlb);
    memset(cpu->a8_tlb_memory_type, 0, sizeof cpu->a8_tlb_memory_type);
    memset(cpu->a8_tlb_par_attributes, 0, sizeof cpu->a8_tlb_par_attributes);
    cpu->tlb_arch_stamp = arch;
    cpu->tlb_gen = 1u;
    /* And the fetch-block cache, which holds a host pointer into the previous
     * machine's RAM. See the fetch_* fields in arm.h. */
    cpu->fetch_host = NULL;
    cpu->fetch_blk  = 0u;
    cpu->fetch_gen  = 0u;
    cpu->fetch_priv = false;
    /* And the data-read block cache, which holds the same kind of pointer. */
    memset(cpu->dread, 0, sizeof cpu->dread);
    memset(cpu->dwrite, 0, sizeof cpu->dwrite);
    cpu->tlb_hits = cpu->tlb_misses = cpu->tlb_flushes = 0;
    cpu->dread_hits = cpu->dread_misses = 0;
    cpu->dwrite_hits = cpu->dwrite_misses = 0;
    cpu->abort_pending = false;
    cpu->abort_fsr = 0;
    cpu->abort_far = 0;
    cpu->irq_line = false;
    cpu->fiq_line = false;
    cpu->excl_valid = false;
    cpu->a8_excl_size = 0u;
    cpu->excl_addr = 0;
    cpu->vfp_fpexc = 0;
    cpu->vfp_fpscr = 0;
    for (int i = 0; i < 32; i++) cpu->vfp_s[i] = 0;
    memset(cpu->a8_vfp_hi, 0, sizeof cpu->a8_vfp_hi);
    /* On reset the ARM1176 enters SVC mode with IRQ, FIQ and imprecise aborts
     * disabled and begins execution from the reset vector (0x0, or 0xffff0000
     * with high vectors). We start at 0x0; the machine layer relocates PC as
     * needed. */
    cpu->cpsr   = ARM_MODE_SVC | ARM_CPSR_I | ARM_CPSR_F | ARM_CPSR_A;
    /* DDI0210C 2.10: ARMv4T has no imprecise-abort mask (CPSR.A). */
    if (arch == ARM_ARCH_V4T) cpu->cpsr &= ~ARM_CPSR_A;
    cpu->cycles = 0;
    cpu->bus    = bus;
    return true;
}

bool arm_reset_cortex_a8(arm_cpu_t *cpu, const arm_bus_t *bus,
                         const arm_a8_config_t *config) {
    if (!cpu || !config || config->revision != ARM_A8_R3P2 ||
        (config->l1_instruction_kib != 16u && config->l1_instruction_kib != 32u) ||
        (config->l1_data_kib != 16u && config->l1_data_kib != 32u) ||
        (config->l2_kib != 0u && config->l2_kib != 128u && config->l2_kib != 256u &&
         config->l2_kib != 512u && config->l2_kib != 1024u)) return false;
    arm_a8_config_t selected = *config; /* May alias reset destination. */
    if (!arm_reset_profile(cpu, bus, ARM_ARCH_V7_CORTEX_A8)) return false;
    cpu->a8_config = selected;
    return true;
}

void arm_bus_set_privileged_svc_handler(arm_bus_t *bus,
                                        arm_privileged_svc_handler_t handler,
                                        void *handler_ctx) {
    bus->privileged_svc_handler = handler;
    bus->privileged_svc_ctx = handler != NULL ? handler_ctx : NULL;
}

bool arm_cond_passed(const arm_cpu_t *c, uint32_t cond) {
    bool N = get_flag(c, ARM_CPSR_N), Z = get_flag(c, ARM_CPSR_Z);
    bool C = get_flag(c, ARM_CPSR_C), V = get_flag(c, ARM_CPSR_V);
    switch (cond & 0xf) {
        case 0x0: return Z;              /* EQ */
        case 0x1: return !Z;             /* NE */
        case 0x2: return C;              /* CS/HS */
        case 0x3: return !C;             /* CC/LO */
        case 0x4: return N;              /* MI */
        case 0x5: return !N;             /* PL */
        case 0x6: return V;              /* VS */
        case 0x7: return !V;             /* VC */
        case 0x8: return C && !Z;        /* HI */
        case 0x9: return !C || Z;        /* LS */
        case 0xa: return N == V;         /* GE */
        case 0xb: return N != V;         /* LT */
        case 0xc: return !Z && (N == V); /* GT */
        case 0xd: return Z || (N != V);  /* LE */
        case 0xe: return true;           /* AL */
        default:  return true;           /* 0xf is the unconditional space; arm_step
                                          * intercepts it before this is reached. */
    }
}

/* Reading r15 as an operand yields the address of the current instruction + 8
 * (the classic ARM pipeline offset). `pc` is the current instruction address. */
static inline uint32_t reg_read(const arm_cpu_t *c, uint32_t pc, unsigned n) {
    return (n == 15) ? pc + 8 : c->r[n];
}

/* 32-bit rotate right. */
static inline uint32_t ror32(uint32_t v, unsigned n) {
    n &= 31u;
    return n ? ((v >> n) | (v << (32 - n))) : v;
}

/* Sign-extend without implementation-defined unsigned-to-signed casts. The
 * subtraction is deliberately unsigned, so negative results wrap to their
 * architectural 32-bit two's-complement bit pattern on every C11 host. */
static inline uint32_t sign_extend8(uint32_t v) {
    v &= 0xffu;
    return (v ^ 0x80u) - 0x80u;
}
static inline uint32_t sign_extend16(uint32_t v) {
    v &= 0xffffu;
    return (v ^ 0x8000u) - 0x8000u;
}

/* Clamp an already shifted signed value to an architectural saturation
 * range. `bits` is 1..32 for SSAT and 0..31 for USAT. The caller owns the
 * sticky Q flag, so these helpers only ever set *saturated, never clear it. */
static inline uint32_t signed_saturate(int64_t value, unsigned bits,
                                       bool *saturated) {
    int64_t limit = INT64_C(1) << (bits - 1u);
    int64_t lo = -limit, hi = limit - 1;
    if (value < lo) { *saturated = true; return (uint32_t)lo; }
    if (value > hi) { *saturated = true; return (uint32_t)hi; }
    return (uint32_t)value;
}

static inline uint32_t unsigned_saturate(int64_t value, unsigned bits,
                                         bool *saturated) {
    int64_t hi = bits ? ((INT64_C(1) << bits) - 1) : 0;
    if (value < 0)  { *saturated = true; return 0u; }
    if (value > hi) { *saturated = true; return (uint32_t)hi; }
    return (uint32_t)value;
}

/* Barrel shifter. Returns the shifted value and, via *carry, the shifter
 * carry-out (seeded with the current C flag for the "unaffected" cases). */
static uint32_t barrel_shift(uint32_t val, unsigned type, unsigned amount,
                             bool reg_amount, bool *carry) {
    switch (type & 3u) {
        case 0: /* LSL */
            if (amount == 0) return val;                 /* C unaffected */
            if (amount < 32) { *carry = (val >> (32 - amount)) & 1u; return val << amount; }
            if (amount == 32) { *carry = val & 1u; return 0; }
            *carry = 0; return 0;
        case 1: /* LSR */
            if (amount == 0) {                           /* imm 0 => LSR #32 */
                if (reg_amount) return val;              /* reg 0 => unaffected */
                *carry = (val >> 31) & 1u; return 0;
            }
            if (amount < 32) { *carry = (val >> (amount - 1)) & 1u; return val >> amount; }
            if (amount == 32) { *carry = (val >> 31) & 1u; return 0; }
            *carry = 0; return 0;
        case 2: /* ASR */
            if (amount == 0) {                           /* imm 0 => ASR #32 */
                if (reg_amount) return val;
                *carry = (val >> 31) & 1u; return (val & 0x80000000u) ? 0xffffffffu : 0;
            }
            if (amount < 32) {
                *carry = (val >> (amount - 1)) & 1u;
                return (uint32_t)((int32_t)val >> amount);
            }
            *carry = (val >> 31) & 1u;
            return (val & 0x80000000u) ? 0xffffffffu : 0;
        default: /* ROR / RRX */
            if (amount == 0) {
                if (reg_amount) return val;              /* reg 0 => unaffected */
                /* imm 0 => RRX: 33-bit rotate through carry */
                { uint32_t res = (val >> 1) | ((*carry ? 1u : 0u) << 31);
                  *carry = val & 1u; return res; }
            }
            amount &= 31u;
            if (amount == 0) { *carry = (val >> 31) & 1u; return val; } /* ROR #32 */
            *carry = (val >> (amount - 1)) & 1u;
            return ror32(val, amount);
    }
}

/* Decode the shifter operand of a data-processing instruction. */
static uint32_t dp_operand2(arm_cpu_t *c, uint32_t pc, uint32_t insn, bool *carry) {
    if (insn & (1u << 25)) {                 /* immediate */
        uint32_t imm  = insn & 0xff;
        uint32_t rot  = ((insn >> 8) & 0xf) * 2;
        uint32_t val  = ror32(imm, rot);
        if (rot != 0) *carry = (val >> 31) & 1u; /* rot 0 leaves C unaffected */
        return val;
    } else {                                  /* register, with shift */
        unsigned rm   = insn & 0xf;
        unsigned type = (insn >> 5) & 3u;
        if (insn & (1u << 4)) {               /* register-specified shift amount */
            unsigned rs  = (insn >> 8) & 0xf;
            unsigned amt = reg_read(c, pc, rs) & 0xff;
            uint32_t rmv = reg_read(c, pc, rm);
            return barrel_shift(rmv, type, amt, true, carry);
        } else {                              /* immediate shift amount */
            unsigned amt = (insn >> 7) & 0x1f;
            uint32_t rmv = reg_read(c, pc, rm);
            return barrel_shift(rmv, type, amt, false, carry);
        }
    }
}

/* Arithmetic flag computation for add-with-carry style ops. */
static uint32_t alu_add(arm_cpu_t *c, uint32_t a, uint32_t b, uint32_t cin, bool set) {
    uint64_t u = (uint64_t)a + (uint64_t)b + (uint64_t)cin;
    uint32_t r = (uint32_t)u;
    if (set) {
        set_flag(c, ARM_CPSR_N, (r >> 31) & 1u);
        set_flag(c, ARM_CPSR_Z, r == 0);
        set_flag(c, ARM_CPSR_C, (u >> 32) & 1u);
        set_flag(c, ARM_CPSR_V, (~(a ^ b) & (a ^ r)) >> 31);
    }
    return r;
}
/* Subtraction is add of the one's complement plus carry-in (borrow = !carry). */
static uint32_t alu_sub(arm_cpu_t *c, uint32_t a, uint32_t b, uint32_t cin, bool set) {
    return alu_add(c, a, ~b, cin, set);
}

static void alu_logic_flags(arm_cpu_t *c, uint32_t r, bool carry, bool set) {
    if (!set) return;
    set_flag(c, ARM_CPSR_N, (r >> 31) & 1u);
    set_flag(c, ARM_CPSR_Z, r == 0);
    set_flag(c, ARM_CPSR_C, carry);
    /* V is preserved by logical operations. */
}

/* ------------------------------------------------------------ instr groups */

static arm_status_t exec_data_processing(arm_cpu_t *c, uint32_t pc, uint32_t insn,
                                         uint32_t *next) {
    unsigned opcode = (insn >> 21) & 0xf;
    bool     S      = (insn >> 20) & 1u;
    unsigned rn     = (insn >> 16) & 0xf;
    unsigned rd     = (insn >> 12) & 0xf;

    /*
     * MOVW / MOVT -- ARMv6T2 and later, so absent on the ARM1176 (ARMv6K).
     *
     *   MOVW: cond 0011 0000 imm4 Rd imm12    (0x03000000)
     *   MOVT: cond 0011 0100 imm4 Rd imm12    (0x03400000)
     *
     * These sit in the opcode 0x8..0xb / S==0 hole below, which is why they are
     * tested first: on ARMv7 they are how a 32-bit constant is built, and
     * compilers emit them constantly, so leaving them to fall into the
     * miscellaneous/control decode would misread every one of them.
     *
     * MOVW zero-extends the 16-bit immediate; MOVT replaces only the top half
     * and must leave the bottom half of Rd untouched. Neither sets flags.
     */
    if (arm_arch_has_movw_movt(c->arch) &&
        ((insn & 0x0fb00000u) == 0x03000000u)) {
        uint32_t imm16 = ((insn >> 4) & 0xf000u) | (insn & 0x0fffu);
        bool top = (insn >> 22) & 1u;
        if (rd == 15u) return ARM_UNDEFINED;   /* UNPREDICTABLE, not a branch */
        c->r[rd] = top ? ((c->r[rd] & 0x0000ffffu) | (imm16 << 16))
                       : imm16;
        return ARM_OK;
    }

    /* Opcodes 0x8..0xb (TST/TEQ/CMP/CMN) are valid comparisons only when S==1.
     * With S==0 this is the ARMv6 miscellaneous/control space (BX, BLX(reg),
     * MRS, MSR, CLZ, ...) — it must NOT fall through to the comparison cases,
     * or e.g. BX would silently execute as TEQ and never branch. */
    if (opcode >= 0x8 && opcode <= 0xb && !S) {
        /* Bit 0 of the target selects the instruction set: set means Thumb. */
        if ((insn & 0x0ffffff0u) == 0x012fff10u) {          /* BX Rm */
            uint32_t t = reg_read(c, pc, insn & 0xf);
            if ((t & 3u) == 2u) return ARM_UNDEFINED;
            if (t & 1u) c->cpsr |= ARM_CPSR_T;
            *next = t & ~1u;
            return ARM_OK;
        }
        if ((insn & 0x0ffffff0u) == 0x012fff30u) {          /* BLX Rm */
            if ((insn & 0xfu) == 15u) return ARM_UNDEFINED;
            uint32_t t = reg_read(c, pc, insn & 0xf);
            if ((t & 3u) == 2u) return ARM_UNDEFINED;
            c->r[14] = pc + 4;
            if (t & 1u) c->cpsr |= ARM_CPSR_T;
            *next = t & ~1u;
            return ARM_OK;
        }

        /*
         * CLZ Rd, Rm — count leading zeros.
         *   cccc 0001 0110 1111 dddd 1111 0001 mmmm
         * Compilers emit this constantly for bit scans, allocators and
         * normalisation, so it is ordinary code rather than a DSP curiosity.
         */
        if ((insn & 0x0fff0ff0u) == 0x016f0f10u) {
            uint32_t v = reg_read(c, pc, insn & 0xfu);
            unsigned n = 0;
            if (!v) n = 32;
            else while (!(v & 0x80000000u)) { v <<= 1; n++; }
            c->r[(insn >> 12) & 0xfu] = n;
            return ARM_OK;
        }

        /*
         * Saturating arithmetic: QADD, QSUB, QDADD, QDSUB.
         *   cccc 0001 0op0 nnnn dddd 0000 0101 mmmm
         * These saturate to INT32_MIN/INT32_MAX rather than wrapping, and set
         * the sticky Q flag (CPSR bit 27) on saturation. Wrapping instead
         * would be silently wrong only at the extremes.
         */
        if ((insn & 0x0f900ff0u) == 0x01000050u) {
            unsigned op = (insn >> 21) & 3u;
            int32_t  m  = (int32_t)reg_read(c, pc, insn & 0xfu);
            int32_t  n  = (int32_t)reg_read(c, pc, (insn >> 16) & 0xfu);
            bool sat = false;
            int64_t acc;

            if (op == 2 || op == 3) {          /* QDADD / QDSUB: double Rn first */
                int64_t d = (int64_t)n * 2;
                if (d > INT32_MAX) { d = INT32_MAX; sat = true; }
                if (d < INT32_MIN) { d = INT32_MIN; sat = true; }
                n = (int32_t)d;
            }
            if (op == 0 || op == 2) acc = (int64_t)m + (int64_t)n;   /* QADD/QDADD */
            else                    acc = (int64_t)m - (int64_t)n;   /* QSUB/QDSUB */

            if (acc > INT32_MAX) { acc = INT32_MAX; sat = true; }
            if (acc < INT32_MIN) { acc = INT32_MIN; sat = true; }

            c->r[(insn >> 12) & 0xfu] = (uint32_t)(int32_t)acc;
            if (sat) c->cpsr |= ARM_CPSR_Q;    /* sticky: only ever set here */
            return ARM_OK;
        }

        {
            bool spsr = (insn >> 22) & 1u;   /* R bit: 0 = CPSR, 1 = SPSR */
            arm_bank_t bank = arm_bank_of_mode(c->cpsr);
            bool has_spsr = (bank != ARM_BANK_USR);

            /* MRS Rd, <psr>: cccc 00010 R 001111 dddd 000000000000 */
            if ((insn & 0x0fbf0fffu) == 0x010f0000u) {
                if (spsr && !has_spsr) return ARM_UNDEFINED; /* no SPSR in USR/SYS */
                c->r[rd] = spsr ? c->spsr[bank] : c->cpsr;
                return ARM_OK;
            }

            /* A1 WFI occupies the zero-field immediate MSR hint space.
             * Preserve other profiles' historical no-op path below. */
            if (c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0x0fffffffu) == 0x0320f003u)
                return exec_a8_wfi(c);

            /* MSR <psr>_fields, Rm | #imm:
             *   register:  cccc 00010 R 10 mask 1111 00000000 mmmm
             *   immediate: cccc 00110 R 10 mask 1111 rot   imm8
             *
             * The SBO field bits[15:12]==0b1111 must be checked, and for the
             * register form bits[11:4]==0 as well. Without them this mask also
             * swallows CLZ, BKPT, QSUB/QDSUB and the SMULxy/SMLAWy DSP space,
             * which would then silently rewrite CPSR — including the mode
             * field — instead of executing or trapping. */
            if ((insn & 0x0fb0fff0u) == 0x0120f000u ||      /* register  */
                (insn & 0x0fb0f000u) == 0x0320f000u) {      /* immediate */
                unsigned fields = (insn >> 16) & 0xfu;
                uint32_t val;
                if (insn & (1u << 25)) {                     /* immediate form */
                    val = ror32(insn & 0xffu, ((insn >> 8) & 0xfu) * 2u);
                } else {
                    val = reg_read(c, pc, insn & 0xfu);
                }
                uint32_t mask = 0;
                if (fields & 1u) mask |= 0x000000ffu;        /* c: control (mode, I/F/T) */
                if (fields & 2u) mask |= 0x0000ff00u;        /* x: extension            */
                if (fields & 4u) mask |= 0x00ff0000u;        /* s: status               */
                if (fields & 8u) mask |= 0xff000000u;        /* f: flags                */

                if (spsr) {
                    if (!has_spsr) return ARM_UNDEFINED;
                    if (c->arch == ARM_ARCH_V4T &&
                        ((val ^ c->spsr[bank]) & mask & 0x0fffff00u))
                        return ARM_UNDEFINED;
                    c->spsr[bank] = (c->spsr[bank] & ~mask) | (val & mask);
                } else {
                    /* User mode may only change the flags byte. */
                    if (!has_spsr && (c->cpsr & ARM_CPSR_MODE_MASK) == ARM_MODE_USR)
                        mask &= 0xff000000u;
                    /* DDI0210C 2.7: reserved bits must be preserved; MSR
                     * must not change CPSR.T. Refuse unpredictable writes,
                     * after User-mode control writes have been discarded. */
                    if (c->arch == ARM_ARCH_V4T &&
                        ((val ^ c->cpsr) & mask & (0x0fffff00u | ARM_CPSR_T)))
                        return ARM_UNDEFINED;
                    uint32_t newcpsr = (c->cpsr & ~mask) | (val & mask);
                    if ((mask & ARM_CPSR_MODE_MASK) != 0u &&
                        !arm_mode_is_valid(newcpsr))
                        return ARM_UNDEFINED;
                    if ((mask & 0x1fu) && (newcpsr & ARM_CPSR_MODE_MASK)
                                          != (c->cpsr & ARM_CPSR_MODE_MASK)) {
                        /* Mode field changed: rebank, then apply the rest. */
                        arm_set_mode(c, newcpsr);
                        c->cpsr = (c->cpsr & ARM_CPSR_MODE_MASK)
                                | (newcpsr & ~ARM_CPSR_MODE_MASK);
                    } else {
                        c->cpsr = newcpsr;
                    }
                }
                return ARM_OK;
            }
        }
        return ARM_UNDEFINED;                    /* unimplemented miscellaneous/control */
    }

    /* ARMv6 register-specified shifts forbid R15 in every operand field. The
     * old ARM7 pipeline quirk sometimes described as a PC+12 read is not a
     * defined result for these ARM1176 encodings. Refuse them before the
     * shifter, ALU, flags, or destination register can change state. */
    if ((insn & (1u << 25)) == 0u && (insn & (1u << 4)) != 0u) {
        unsigned rm = insn & 0xfu;
        unsigned rs = (insn >> 8) & 0xfu;
        if (rd == 15u || rn == 15u || rm == 15u || rs == 15u)
            return ARM_UNDEFINED;
    }

    /* Data-processing writes to PC with S set are exception returns. User and
     * System have no SPSR, and restoring an unimplemented/invalid mode would
     * otherwise make arm_bank_of_mode silently alias it onto the User bank.
     * Reject both cases before arithmetic changes flags or PC. */
    bool writes_result = opcode < 8u || opcode >= 12u;
    if (writes_result && rd == 15u && S) {
        arm_bank_t b = arm_bank_of_mode(c->cpsr);
        if (b == ARM_BANK_USR || !arm_mode_is_valid(c->spsr[b]))
            return ARM_UNDEFINED;
    }

    bool shifter_carry = get_flag(c, ARM_CPSR_C);
    uint32_t op2 = dp_operand2(c, pc, insn, &shifter_carry);
    uint32_t a   = reg_read(c, pc, rn);
    uint32_t cin = get_flag(c, ARM_CPSR_C) ? 1u : 0u;
    uint32_t res = 0;
    bool     writes = true;

    switch (opcode) {
        case 0x0: res = a & op2;  alu_logic_flags(c, res, shifter_carry, S); break; /* AND */
        case 0x1: res = a ^ op2;  alu_logic_flags(c, res, shifter_carry, S); break; /* EOR */
        case 0x2: res = alu_sub(c, a, op2, 1, S);        break;                      /* SUB */
        case 0x3: res = alu_sub(c, op2, a, 1, S);        break;                      /* RSB */
        case 0x4: res = alu_add(c, a, op2, 0, S);        break;                      /* ADD */
        case 0x5: res = alu_add(c, a, op2, cin, S);      break;                      /* ADC */
        case 0x6: res = alu_sub(c, a, op2, cin, S);      break;                      /* SBC */
        case 0x7: res = alu_sub(c, op2, a, cin, S);      break;                      /* RSC */
        case 0x8: (void)(a & op2);  alu_logic_flags(c, a & op2, shifter_carry, true); writes = false; break; /* TST */
        case 0x9: alu_logic_flags(c, a ^ op2, shifter_carry, true); writes = false; break;               /* TEQ */
        case 0xa: alu_sub(c, a, op2, 1, true);   writes = false; break;             /* CMP */
        case 0xb: alu_add(c, a, op2, 0, true);   writes = false; break;             /* CMN */
        case 0xc: res = a | op2;  alu_logic_flags(c, res, shifter_carry, S); break; /* ORR */
        case 0xd: res = op2;      alu_logic_flags(c, res, shifter_carry, S); break; /* MOV */
        case 0xe: res = a & ~op2; alu_logic_flags(c, res, shifter_carry, S); break; /* BIC */
        case 0xf: res = ~op2;     alu_logic_flags(c, res, shifter_carry, S); break; /* MVN */
    }

    if (writes) {
        /* ARMv7 ALUWritePC interworks for ordinary A32 result writes. Keep
         * ARM1176's BranchWritePC behavior and SPSR-based exception returns.
         * BXWritePC's low bits 10 are UNPREDICTABLE: refuse them before
         * publishing the destination or changing the instruction set. */
        if (rd == 15u && !S &&
            (c->arch == ARM_ARCH_V7_CORTEX_A8 || c->arch == ARM_ARCH_V7_SWIFT)) {
            if ((res & 3u) == 2u) return ARM_UNDEFINED;
            c->cpsr = (c->cpsr & ~ARM_CPSR_T) | ((res & 1u) ? ARM_CPSR_T : 0u);
        }
        c->r[rd] = res;
        if (rd == 15) {
            /* Writing PC with S set is an exception return (the classic
             * "SUBS pc, lr, #4" ending an IRQ handler): CPSR comes from the
             * current mode's SPSR, which also undoes the flag update above. */
            if (S) {
                arm_bank_t b = arm_bank_of_mode(c->cpsr);
                if (b != ARM_BANK_USR) {
                    uint32_t s = c->spsr[b];
                    arm_set_mode(c, s);
                    c->cpsr = (c->cpsr & ARM_CPSR_MODE_MASK) | (s & ~ARM_CPSR_MODE_MASK);
                }
            }
            /*
             * Align for the instruction set we are landing in, not the one we
             * came from. When S is set the SPSR restore above has just put T
             * back, so a handler returning to interrupted Thumb code must
             * align to a halfword. Forcing word alignment silently rewinds the
             * resume address by 2 whenever the interrupted Thumb instruction
             * sat at an odd halfword, and the guest re-executes the preceding
             * instruction — which is how a zone free ended up unlocking a
             * mutex at address 1.
             *
             * Ordinary ARMv7 writes use the state selected above. ARM1176
             * keeps T clear and word-aligns the result without interworking.
             */
            *next = res & ((c->cpsr & ARM_CPSR_T) ? ~1u : ~3u);
        }
    }
    return ARM_OK;
}

static arm_status_t exec_branch(arm_cpu_t *c, uint32_t pc, uint32_t insn, uint32_t *next) {
    int32_t off = (int32_t)(insn << 8) >> 6;   /* sign-extend 24-bit, <<2 */
    if (insn & (1u << 24)) c->r[14] = pc + 4;   /* BL: LR = return address */
    *next = (pc + 8 + off) & ~3u;
    return ARM_OK;
}

static arm_status_t exec_single_transfer(arm_cpu_t *c, uint32_t pc, uint32_t insn,
                                         uint32_t *next) {
    bool I = (insn >> 25) & 1u;  /* 0 => immediate offset, 1 => register offset */
    bool P = (insn >> 24) & 1u;  /* pre/post index */
    bool U = (insn >> 23) & 1u;  /* add/subtract offset */
    bool B = (insn >> 22) & 1u;  /* byte/word */
    bool W = (insn >> 21) & 1u;  /* writeback */
    bool L = (insn >> 20) & 1u;  /* load/store */
    unsigned rn = (insn >> 16) & 0xf;
    unsigned rd = (insn >> 12) & 0xf;
    bool writeback = !P || W;
    bool load_same_base_zero_post =
        L && !I && !P && !W && rn == rd && rd != 15u &&
        (insn & 0xfffu) == 0u;

    /* Addressing mode 2 marks these operand combinations UNPREDICTABLE. Trap
     * them before calculating an address or touching the bus rather than
     * guessing which result wins. There is one bounded ARMv6-era exception:
     * legacy startup code uses LDR Rd,[Rd],#0. Its writeback is arithmetically
     * a no-op, and the loaded value wins. Keep every nonzero, register-offset,
     * pre-indexed and store overlap fail-closed. An R15 offset/base has no
     * defined writeback value, and byte transfers cannot name R15 as data. */
    if (writeback &&
        (rn == 15u || (rn == rd && !load_same_base_zero_post)))
        return ARM_UNDEFINED;
    if (I && (insn & 0xfu) == 15u) return ARM_UNDEFINED;
    if (B && rd == 15u) return ARM_UNDEFINED;
    if (L && !P && W && rd == 15u) return ARM_UNDEFINED; /* LDRT pc */

    uint32_t offset;
    if (!I) {
        offset = insn & 0xfff;
    } else {
        unsigned rm = insn & 0xf, type = (insn >> 5) & 3u, amt = (insn >> 7) & 0x1f;
        bool carry = get_flag(c, ARM_CPSR_C);
        offset = barrel_shift(reg_read(c, pc, rm), type, amt, false, &carry);
    }

    uint32_t base = reg_read(c, pc, rn);
    uint32_t addr = P ? (U ? base + offset : base - offset) : base;

    /* P==0 && W==1 is the translation form (LDRT/STRT/LDRBT/STRBT): the access
     * is performed as if unprivileged. */
    bool priv = (!P && W) ? false : cpu_is_priv(c);

    if (L) { /* load */
        /* LDR-to-PC is not an ordinary WLoad. With SCTLR.A set it raises the
         * alignment fault; with A clear, both legacy and ARMv6 unaligned modes
         * classify the operation as UNPREDICTABLE. Never rotate/fix it up or
         * touch memory in either case. */
        if (rd == 15u && (addr & 3u) != 0u) {
            if ((c->cp15.sctlr & ARM_SCTLR_A) != 0u) {
                note_alignment_abort(c, addr, false);
                return ARM_OK;
            }
            return ARM_UNDEFINED;
        }
        uint32_t val = B ? mem_r8_as(c, addr, priv)
                         : mem_r32_as(c, addr, priv);
        /* Base Restored Abort Model: on a fault the destination and base must
         * be left untouched so the handler can fix the mapping and re-execute. */
        if (c->abort_pending) return ARM_OK;
        if (c->arch != ARM_ARCH_V4T && rd == 15u && (val & 3u) == 2u)
            return ARM_UNDEFINED;
        c->r[rd] = val;
        if (rd == 15 && c->arch == ARM_ARCH_V4T) {
            *next = val & ~3u; /* Before ARMv5, loads do not change state. */
        } else if (rd == 15) {               /* ARMv5+ LDR to PC interworks */
            if (val & 1u) c->cpsr |= ARM_CPSR_T; else c->cpsr &= ~ARM_CPSR_T;
            *next = val & (uint32_t)((val & 1u) ? ~1u : ~3u);
        }
    } else {  /* store */
        /* ARM STR stores PC as the address of the instruction plus 12. This is
         * one of the few contexts where R15 does not have its usual PC+8
         * operand value. */
        uint32_t val = (rd == 15u) ? pc + 12u : c->r[rd];
        if (B) mem_w8_as(c, addr, (uint8_t)val, priv);
        else   mem_w32_as(c, addr, val, priv);
        if (c->abort_pending) return ARM_OK;
    }

    /* Writeback: post-indexed always writes back; pre-indexed writes back if W. */
    if (!P) {
        addr = U ? base + offset : base - offset;
        if (!load_same_base_zero_post) c->r[rn] = addr;
    }
    else if (W) { c->r[rn] = addr; }
    return ARM_OK;
}

/* A32/T32 dual transfers without LPAE are two ordered word accesses. Each
 * word uses the shared little-endian translation path. Buffer a load pair until
 * both accesses succeed; a completed first store remains visible on abort.
 * Register/addressing constraints and writeback belong to the decoder. */
static bool transfer_doubleword(arm_cpu_t *c, uint32_t address, unsigned rt,
                                unsigned rt2, bool store) {
    if (!prepare_multiword_address(c, &address, 4u, store)) return false;
    if (store) {
        mem_w32(c, address, c->r[rt]);
        if (c->abort_pending) return false;
        mem_w32(c, address + 4u, c->r[rt2]);
        if (c->abort_pending) return false;
    } else {
        uint32_t first = mem_r32(c, address);
        if (c->abort_pending) return false;
        uint32_t second = mem_r32(c, address + 4u);
        if (c->abort_pending) return false;
        c->r[rt] = first;
        c->r[rt2] = second;
    }
    return true;
}

/* Extra load/store: LDRH/STRH/LDRSB/LDRSH (halfword and sign-extending forms)
 * plus the doubleword pair LDRD/STRD.
 * Encoding: cccc 000 P U I W L nnnn tttt iiii 1SH1 iiii, with SH != 00.
 * I selects an 8-bit immediate offset (split across bits[11:8] and bits[3:0])
 * versus a register offset in Rm.
 *
 * The doubleword forms are the two encodings with L == 0 and SH != 01: they
 * reuse the L bit as part of the operation, so LDRD (SH == 10) is a LOAD even
 * though L is clear. Everything else about them — addressing mode 3, the
 * operand restrictions, the writeback rules — is shared with the halfword
 * forms and is deliberately not duplicated below. */
static arm_status_t exec_extra_transfer(arm_cpu_t *c, uint32_t pc, uint32_t insn,
                                        uint32_t *next) {
    bool P = (insn >> 24) & 1u;
    bool U = (insn >> 23) & 1u;
    bool I = (insn >> 22) & 1u;
    bool W = (insn >> 21) & 1u;
    bool L = (insn >> 20) & 1u;
    unsigned rn = (insn >> 16) & 0xf;
    unsigned rd = (insn >> 12) & 0xf;
    unsigned sh = (insn >> 5) & 3u;
    bool writeback = !P || W;
    bool doubleword = !L && sh != 1u;      /* LDRD (sh==2) / STRD (sh==3) */

    /* Every halfword/sign-extending form reserves R15 as the destination; do
     * not let a malformed encoding branch through a truncated load. */
    if (rd == 15u) return ARM_UNDEFINED;

    /* Addressing mode 3 has no unprivileged P=0,W=1 form. In the register
     * form bits[11:8] are SBZ and Rm cannot be R15. As in addressing mode 2,
     * a writeback base cannot be R15 or alias the data register. Reject every
     * case before even reading device-like memory. */
    if (!P && W) return ARM_UNDEFINED;
    if (writeback && (rn == 15u || rn == rd)) return ARM_UNDEFINED;
    if (!I && ((((insn >> 8) & 0xfu) != 0u) || (insn & 0xfu) == 15u))
        return ARM_UNDEFINED;
    /* Mode 3 permits this overlap only from ARMv6 onward (DDI0100I A5.3.5/7).
     * The partial ARMv4T profile must not inherit the later writeback rule. */
    if (c->arch == ARM_ARCH_V4T && !I && writeback && rn == (insn & 0xfu))
        return ARM_UNDEFINED;

    /* LDRD/STRD name a register PAIR, Rd and Rd+1, so Rd must be even — an odd
     * Rd has no defined pairing — and cannot be R14, which would make R15 the
     * second half. (Rd == 15 is already refused above, so those two rules
     * together are exactly "neither half may be R15".) A writeback base cannot
     * alias EITHER half; the Rd case is covered above, Rd+1 is here. All are
     * UNPREDICTABLE, so trap before an address is formed or the bus is touched. */
    if (doubleword) {
        if ((rd & 1u) != 0u || rd == 14u) return ARM_UNDEFINED;
        if (writeback && rn == rd + 1u)   return ARM_UNDEFINED;
    }

    uint32_t offset = I ? ((((insn >> 8) & 0xf) << 4) | (insn & 0xf))
                        : reg_read(c, pc, insn & 0xf);
    uint32_t base = reg_read(c, pc, rn);
    uint32_t addr = P ? (U ? base + offset : base - offset) : base;

    if ((sh == 1u || (L && sh == 3u)) &&
        legacy_halfword_unpredictable(c, addr))
        return ARM_UNDEFINED;

    if (doubleword) {
        bool store = sh == 3u;             /* sh==2 is LDRD, sh==3 is STRD */

        /*
         * ARMv6 relaxed the ARMv5TE doubleword-alignment requirement: the pair
         * is two ordinary word accesses and needs only word alignment, under
         * the same U/A matrix LDM/STM uses (ARM1176 TRM DDI0301H, 6.11). With
         * U set, a word-aligned-but-not-doubleword-aligned address is legal;
         * in the legacy U=0/A=0 configuration the transfer aligns down.
         *
         * The aligned-down value is kept in a local so it cannot leak into the
         * pre-indexed writeback below, exactly as LDM/STM computes its own
         * writeback independently of the address it transfers from.
         */
        if (!transfer_doubleword(c, addr, rd, rd + 1u, store)) return ARM_OK;
    } else if (L) {
        uint32_t val;
        switch (sh) {
            case 1: val = mem_r16(c, addr); break;   /* LDRH  */
            case 2: val = (uint32_t)(int32_t)(int8_t) mem_r8(c, addr); break;  /* LDRSB */
            case 3: val = (uint32_t)(int32_t)(int16_t)mem_r16(c, addr); break; /* LDRSH */
            default: return ARM_UNDEFINED;
        }
        if (c->abort_pending) return ARM_OK;      /* base-restored abort model */
        c->r[rd] = val;
        if (rd == 15) *next = val & ~3u;
    } else {
        mem_w16(c, addr, (uint16_t)reg_read(c, pc, rd)); /* STRH */
        if (c->abort_pending) return ARM_OK;
    }

    if (!P) { addr = U ? base + offset : base - offset; c->r[rn] = addr; }
    else if (W) { c->r[rn] = addr; }
    return ARM_OK;
}

/* Block data transfer: LDM/STM in all four addressing modes.
 * Encoding: cccc 100 P U S W L nnnn register_list(16).
 * Registers always move in increasing register order at increasing addresses;
 * P/U only decide where the run of addresses starts. */
static arm_status_t exec_block_transfer(arm_cpu_t *c, uint32_t pc, uint32_t insn,
                                        uint32_t *next) {
    bool P = (insn >> 24) & 1u;
    bool U = (insn >> 23) & 1u;
    bool S = (insn >> 22) & 1u;
    bool W = (insn >> 21) & 1u;
    bool L = (insn >> 20) & 1u;
    unsigned rn = (insn >> 16) & 0xf;
    uint32_t list = insn & 0xffffu;

    if (list == 0) return ARM_UNDEFINED;     /* empty list is unpredictable */
    if (rn == 15u) return ARM_UNDEFINED;     /* PC as a multiple-transfer base */

    /*
     * S=1 has two meanings. With PC in a load list it is an exception return
     * (CPSR <- SPSR). Otherwise it transfers the USER bank regardless of the
     * current mode — which is how a kernel saves and restores user context on
     * exception entry. Real XNU does exactly that with "STMIA sp,{r0-r14}^".
     */
    bool restore_cpsr = false;
    bool user_bank    = false;
    if (S) {
        if (L && (list & (1u << 15))) restore_cpsr = true;
        else                          user_bank = true;
    }

    if (restore_cpsr) {
        arm_bank_t b = arm_bank_of_mode(c->cpsr);
        if (b == ARM_BANK_USR || !arm_mode_is_valid(c->spsr[b]))
            return ARM_UNDEFINED;
    }

    /* LDM(2)/STM(2) are specifically privileged user-bank transfers. User and
     * System modes have no distinct privileged/user register view for this
     * encoding, so the architecture marks both cases UNPREDICTABLE. Refuse the
     * instruction before it can touch attacker-selected memory. */
    if (user_bank) {
        uint32_t mode = c->cpsr & ARM_CPSR_MODE_MASK;
        if (mode == ARM_MODE_USR || mode == ARM_MODE_SYS)
            return ARM_UNDEFINED;
    }

    /*
     * The user-bank forms are LDM(2)/STM(2), and the architecture states their
     * operand restriction flatly: "the W bit must not be set" (ARM ARM, ARMv6,
     * A4.1.21 / A4.1.42) — W == 1 here is UNPREDICTABLE. There is no defensible
     * answer to give: writeback would have to land in EITHER the current mode's
     * Rn or the user bank's, and the two choices differ precisely when Rn is
     * r13, which is the only base XNU ever uses with this form. Guessing one
     * would corrupt a stack pointer silently. Trap instead, and name it.
     *
     * Nothing in the shipped kernel needs this: every `^` transfer in xnu-1357's
     * ARM code — _fleh_swi+0x8, _fleh_undef+0x20, _fleh_prefabt+0x18,
     * _fleh_dataabt+0x18, _fleh_irq+0x18 and _thread_exception_return+0x58 —
     * encodes W == 0 (0xe8cd7fff / 0xe8dd7fff).
     */
    if (user_bank && W) return ARM_UNDEFINED;

    /* Writeback with an ARM LDM base in the list has no defined final Rn.
     * For STM it is defined only when Rn is the lowest register stored; in
     * every other ordering the value emitted for Rn is UNPREDICTABLE. */
    if (W && (list & (1u << rn)) != 0u) {
        if (L) return ARM_UNDEFINED;
        uint32_t lower = rn == 0u ? 0u : ((1u << rn) - 1u);
        if ((list & lower) != 0u) return ARM_UNDEFINED;
    }

    unsigned n = 0;
    for (unsigned i = 0; i < 16; i++) if (list & (1u << i)) n++;

    uint32_t base = reg_read(c, pc, rn);
    uint32_t addr, wb;
    if (U) { addr = P ? base + 4u : base;                  wb = base + 4u * n; }
    else   { addr = P ? base - 4u * n : base - 4u * n + 4u; wb = base - 4u * n; }

    if (!prepare_multiword_address(c, &addr, 4u, !L)) return ARM_OK;

    /* Loaded values are buffered and only committed once every access has
     * succeeded: the base-restored abort model requires that a data abort part
     * way through an LDM leaves the register file (and especially Rn) as it
     * was, so the handler can map the page and re-execute the instruction. */
    uint32_t loaded[16];
    for (unsigned i = 0; i < 16; i++) {
        if (!(list & (1u << i))) continue;
        if (L) {
            loaded[i] = mem_r32(c, addr);
        } else {
            /* Like STR, storing R15 in an STM writes PC+12. The S/user-bank
             * form does not change that value. */
            uint32_t value = (i == 15u) ? pc + 12u
                              : user_bank ? reg_read_user(c, pc, i)
                                          : c->r[i];
            mem_w32(c, addr, value);
        }
        if (c->abort_pending) return ARM_OK;
        addr += 4u;
    }

    if (L) {
        /* Plain LDM interworks from bit 0, so an ARM destination ending in
         * 0b10 is not representable. The exception-return LDM(3) is kept on
         * its established restored-state align-down path below. */
        if (c->arch != ARM_ARCH_V4T && !restore_cpsr && (list & (1u << 15)) != 0u &&
            (loaded[15] & 3u) == 2u)
            return ARM_UNDEFINED;
        /* LDM(3) takes instruction state from SPSR, not from loaded PC bit 0.
         * Returning to ARM with bit 1 set is therefore an unrepresentable
         * halfword target, not a value to round down. Validate before any
         * destination register or writeback is committed. */
        if (restore_cpsr && (list & (1u << 15)) != 0u) {
            uint32_t s = c->spsr[arm_bank_of_mode(c->cpsr)];
            if ((s & ARM_CPSR_T) == 0u && (loaded[15] & 2u) != 0u)
                return ARM_UNDEFINED;
        }
        for (unsigned i = 0; i < 16; i++) {
            if (!(list & (1u << i))) continue;
            if (user_bank) { reg_write_user(c, i, loaded[i]); continue; }
            c->r[i] = loaded[i];
            if (i == 15 && !restore_cpsr && c->arch == ARM_ARCH_V4T) {
                *next = loaded[i] & ~3u;
            } else if (i == 15 && !restore_cpsr) {
                /* ARMv5 and later: loading PC INTERWORKS. Bit 0 selects the
                 * instruction set, so "POP {..,pc}" returning to a Thumb caller
                 * must switch to Thumb. Masking bit 0 off without setting T
                 * leaves the CPU decoding Thumb bytes as ARM — which is exactly
                 * how real XNU ended up executing garbage and taking a
                 * spurious SWI. */
                if (loaded[i] & 1u) c->cpsr |= ARM_CPSR_T;
                else                c->cpsr &= ~ARM_CPSR_T;
                *next = loaded[i] & (uint32_t)((loaded[i] & 1u) ? ~1u : ~3u);
            }
            /* The exception-return form (LDM {...,pc}^) is deliberately NOT
             * handled here: there, bit 0 of the loaded word is not a Thumb
             * selector — T comes from the SPSR, which has not been restored
             * yet. It is finished below, after the restore. */
        }
    }

    /* On LDM with Rn in the list, the loaded value wins over writeback. */
    if (W && !(L && (list & (1u << rn)))) c->r[rn] = wb;

    /* Exception return: writeback lands in the handler's banked Rn above,
     * then CPSR <- SPSR rebanks us into the interrupted mode. */
    if (restore_cpsr) {
        arm_bank_t b = arm_bank_of_mode(c->cpsr);
        uint32_t s = c->spsr[b];
        arm_set_mode(c, s);
        c->cpsr = (c->cpsr & ARM_CPSR_MODE_MASK) | (s & ~ARM_CPSR_MODE_MASK);

        /* Now that T is back, finish the PC write for LDM {...,pc}^. The
         * restored T decides both the instruction set and the alignment; bit 0
         * of the loaded word is part of the address, not a selector. Doing
         * this before the restore — as the plain-LDM path above does — would
         * both interwork off the wrong bit and align for the wrong state. */
        if (L && (list & (1u << 15)))
            *next = loaded[15] & (uint32_t)((c->cpsr & ARM_CPSR_T) ? ~1u : ~3u);
    }
    return ARM_OK;
}

/* Shared A32/T32 bit selection after their distinct operand restrictions.
 * The encoded limit is width-1 for extraction, inclusive MSB for insertion.
 * Validate before shifting, including the full-width case. */
static arm_status_t exec_bitfield(arm_cpu_t *c, unsigned rd, unsigned rn,
        unsigned lsb, unsigned limit, bool insert, bool sign) {
    if (insert ? limit < lsb : lsb + limit >= 32u) return ARM_UNDEFINED;
    unsigned width = insert ? limit - lsb + 1u : limit + 1u;
    uint32_t mask = UINT32_MAX >> (32u - width);
    uint32_t source = rn == 15u ? 0u : c->r[rn]; /* Insertion Rn=PC selects BFC. */
    uint32_t result;
    if (insert) result = (c->r[rd] & ~(mask << lsb)) | ((source & mask) << lsb);
    else {
        result = (source >> lsb) & mask;
        if (sign && (result & (1u << (width - 1u)))) result |= ~mask;
    }
    c->r[rd] = result;
    return ARM_OK;
}

/*
 * ARM media space, including profile-gated ARMv6T2 bitfields. Real XNU and its
 * userland use these in ordinary compiled code, so they are not optional.
 *
 *   extend: cccc 0110 1 op nnnn dddd rr00 0111 mmmm
 *           Rn == 15 is the plain form; otherwise the result is added to Rn.
 *           rr rotates the source right by rr*8 before extracting.
 */
static int64_t dsp_signed_word(uint32_t value) {
    return (value & 0x80000000u) ? (int64_t)value - INT64_C(4294967296)
                                 : (int64_t)value;
}

/* DDI 0406C.b A8.8.184..186: signed 32x32 products fit int64, but the
 * accumulation need not. Unsigned arithmetic gives the required low 64 bits
 * without shifting a negative value or overflowing a signed intermediate. */
static uint32_t signed_highword(uint32_t n, uint32_t m, uint32_t a,
                                bool subtract, bool round) {
    uint64_t product = (uint64_t)(dsp_signed_word(n) * dsp_signed_word(m));
    uint64_t accumulator = (uint64_t)a << 32;
    uint64_t result = subtract ? accumulator - product : accumulator + product;
    if (round) result += UINT64_C(0x80000000);
    return (uint32_t)(result >> 32);
}

static arm_status_t exec_media(arm_cpu_t *c, uint32_t pc, uint32_t insn) {
    /* BFC/BFI/SBFX/UBFX A1 (DDI0406C.b A8.8.19/20/164/246).
     * Unlike T32, A32 permits SP operands. Rn=PC selects BFC for insertion
     * and is unpredictable for extraction; Rd=PC is always unpredictable. */
    uint32_t bitfield = insn & 0x0fe00070u;
    if (bitfield == 0x07c00010u || bitfield == 0x07a00050u || bitfield == 0x07e00050u) {
        if (!arm_arch_has_a32_bitfield(c->arch)) return ARM_UNDEFINED;
        unsigned rd = (insn >> 12) & 15u, rn = insn & 15u;
        bool insert = bitfield == 0x07c00010u;
        if (rd == 15u || (!insert && rn == 15u)) return ARM_UNDEFINED;
        return exec_bitfield(c, rd, rn, (insn >> 7) & 31u, (insn >> 16) & 31u,
                             insert, bitfield == 0x07a00050u);
    }
    if ((insn & 0x0f8003f0u) == 0x06800070u) {
        unsigned op  = (insn >> 20) & 0xfu;
        unsigned rn  = (insn >> 16) & 0xfu;
        unsigned rd  = (insn >> 12) & 0xfu;
        unsigned rm  = insn & 0xfu;
        unsigned rot = (insn >> 10) & 3u;
        uint32_t v;
        uint32_t res;

        /* ARM ARM DDI0100I A4-216..226 and A4-274..284: Rd and Rm == PC are
         * UNPREDICTABLE. Refuse those encodings instead of turning an extend
         * into an accidental branch or reading the pipelined PC. Rn == PC
         * names the non-adding form and is therefore valid. */
        if (rd == 15u || rm == 15u) return ARM_UNDEFINED;
        v = ror32(reg_read(c, pc, rm), rot * 8u);

        /* SXTB16/SXTAB16 and UXTB16/UXTAB16 operate as two independent
         * 16-bit lanes. Each selected byte is extended to 16 bits, then (for
         * Rn != PC) added to the corresponding Rn halfword modulo 2^16. A
         * carry from the low lane must never leak into the high lane. */
        if (op == 0x8u || op == 0xcu) {
            uint16_t lo_ext, hi_ext;
            uint16_t lo_base = 0u, hi_base = 0u;
            if (op == 0x8u) {                                  /* SXT(A)B16 */
                lo_ext = (uint16_t)sign_extend8(v);
                hi_ext = (uint16_t)sign_extend8(v >> 16);
            } else {                                           /* UXT(A)B16 */
                lo_ext = (uint16_t)(uint8_t)v;
                hi_ext = (uint16_t)(uint8_t)(v >> 16);
            }
            if (rn != 15u) {
                uint32_t base = reg_read(c, pc, rn);
                lo_base = (uint16_t)base;
                hi_base = (uint16_t)(base >> 16);
            }
            res = (uint32_t)(uint16_t)(lo_base + lo_ext)
                | ((uint32_t)(uint16_t)(hi_base + hi_ext) << 16);
            c->r[rd] = res;
            return ARM_OK;
        }

        switch (op) {
            case 0xa: res = sign_extend8(v);                           break; /* SXTB  */
            case 0xb: res = sign_extend16(v);                          break; /* SXTH  */
            case 0xe: res = v & 0xffu;                                break; /* UXTB  */
            case 0xf: res = v & 0xffffu;                              break; /* UXTH  */
            default:  return ARM_UNDEFINED;
        }
        if (rn != 15) res += reg_read(c, pc, rn);          /* accumulate form */
        c->r[rd] = res;
        return ARM_OK;
    }

    /* REV / REV16 / REVSH */
    if ((insn & 0x0fff0ff0u) == 0x06bf0f30u) {             /* REV */
        unsigned rd = (insn >> 12) & 0xfu, rm = insn & 0xfu;
        if (rd == 15u || rm == 15u) return ARM_UNDEFINED;
        uint32_t v = reg_read(c, pc, rm);
        c->r[rd] =
            ((v & 0xffu) << 24) | ((v & 0xff00u) << 8)
          | ((v >> 8) & 0xff00u) | ((v >> 24) & 0xffu);
        return ARM_OK;
    }
    if ((insn & 0x0fff0ff0u) == 0x06bf0fb0u) {             /* REV16 */
        unsigned rd = (insn >> 12) & 0xfu, rm = insn & 0xfu;
        if (rd == 15u || rm == 15u) return ARM_UNDEFINED;
        uint32_t v = reg_read(c, pc, rm);
        c->r[rd] =
            ((v & 0x00ffu) << 8) | ((v & 0xff00u) >> 8)
          | ((v & 0x00ff0000u) << 8) | ((v & 0xff000000u) >> 8);
        return ARM_OK;
    }
    if ((insn & 0x0fff0ff0u) == 0x06ff0fb0u) {             /* REVSH */
        unsigned rd = (insn >> 12) & 0xfu, rm = insn & 0xfu;
        if (rd == 15u || rm == 15u) return ARM_UNDEFINED;
        uint32_t v = reg_read(c, pc, rm);
        uint16_t h = (uint16_t)(((v & 0xffu) << 8) | ((v >> 8) & 0xffu));
        c->r[rd] = sign_extend16(h);
        return ARM_OK;
    }
    /*
     * ARMv6 parallel (SIMD) addition and subtraction.
     *
     *   cccc 0110 0aaa nnnn dddd 1111 ooo1 mmmm
     *
     * aaa selects the class and ooo the lane operation. The whole family is
     * implemented together rather than just the encoding that stopped a boot:
     * these differ only in how one lane result is reduced, so implementing one
     * and leaving its neighbours to trap would hide the next stop behind an
     * identical shape. That is the same reasoning the paired-extend family was
     * implemented under.
     *
     * Lane arithmetic is done in wider signed/unsigned intermediates and only
     * then narrowed, so a carry or borrow can never leak between lanes.
     *
     * Only the plain signed and unsigned classes write GE; the saturating and
     * halving classes leave it alone, which is what SEL then reads.
     */
    if ((insn & 0x0f800f10u) == 0x06000f10u) {
        unsigned cls = (insn >> 20) & 7u;    /* 1 S, 2 Q, 3 SH, 5 U, 6 UQ, 7 UH */
        unsigned op  = (insn >> 5) & 7u;
        unsigned rn  = (insn >> 16) & 0xfu;
        unsigned rd  = (insn >> 12) & 0xfu;
        unsigned rm  = insn & 0xfu;
        if (cls == 0u || cls == 4u) return ARM_UNDEFINED;
        if (op == 5u || op == 6u)   return ARM_UNDEFINED;
        /* Rd, Rn or Rm == PC is UNPREDICTABLE; refuse rather than invent. */
        if (rd == 15u || rn == 15u || rm == 15u) return ARM_UNDEFINED;

        uint32_t a = reg_read(c, pc, rn), b = reg_read(c, pc, rm);
        bool byte    = (op == 4u || op == 7u);
        bool is_sub  = (op == 3u || op == 7u);
        bool exch_as = (op == 1u);           /* ASX: sub low, add high  */
        bool exch_sa = (op == 2u);           /* SAX: add low, sub high  */
        bool sgn     = (cls == 1u || cls == 2u || cls == 3u);
        bool sat     = (cls == 2u || cls == 6u);
        bool halve   = (cls == 3u || cls == 7u);
        bool writes_ge = (cls == 1u || cls == 5u);

        unsigned lanes = byte ? 4u : 2u;
        unsigned width = byte ? 8u : 16u;
        uint32_t result = 0, ge = 0;

        for (unsigned i = 0; i < lanes; i++) {
            unsigned sh = i * width;
            uint32_t am = (a >> sh) & (byte ? 0xffu : 0xffffu);
            /* The exchange forms pair lane 0 with lane 1 of the other operand;
             * they are defined only for the halfword operations. */
            unsigned bi = (!byte && (exch_as || exch_sa)) ? (1u - i) : i;
            uint32_t bm = (b >> (bi * width)) & (byte ? 0xffu : 0xffffu);

            bool sub = is_sub;
            if (exch_as) sub = (i == 0u);    /* low subtracts, high adds */
            if (exch_sa) sub = (i == 1u);    /* low adds, high subtracts */

            int64_t  sv;                      /* signed full-precision lane   */
            uint64_t uv;                      /* unsigned full-precision lane */
            int64_t  as = sgn ? (byte ? (int64_t)(int8_t)am
                                      : (int64_t)(int16_t)am)
                              : (int64_t)am;
            int64_t  bs = sgn ? (byte ? (int64_t)(int8_t)bm
                                      : (int64_t)(int16_t)bm)
                              : (int64_t)bm;
            sv = sub ? (as - bs) : (as + bs);
            uv = sub ? ((uint64_t)am - (uint64_t)bm)
                     : ((uint64_t)am + (uint64_t)bm);

            uint32_t lane;
            if (halve) {
                /* Arithmetic shift for the signed classes, logical for the
                 * unsigned ones; the halving forms never saturate. */
                lane = sgn ? (uint32_t)(int32_t)(sv >> 1)
                           : (uint32_t)((sub ? (int64_t)am - (int64_t)bm
                                             : (int64_t)am + (int64_t)bm) >> 1);
            } else if (sat) {
                if (sgn) {
                    int64_t lo = byte ? -128 : -32768;
                    int64_t hi = byte ?  127 :  32767;
                    if (sv < lo) sv = lo;
                    if (sv > hi) sv = hi;
                    lane = (uint32_t)(int32_t)sv;
                } else {
                    int64_t s = sub ? ((int64_t)am - (int64_t)bm)
                                    : ((int64_t)am + (int64_t)bm);
                    int64_t hi = byte ? 255 : 65535;
                    if (s < 0)  s = 0;
                    if (s > hi) s = hi;
                    lane = (uint32_t)s;
                }
            } else {
                lane = (uint32_t)(sgn ? (uint64_t)sv : uv);
            }

            uint32_t mask = byte ? 0xffu : 0xffffu;
            result |= (lane & mask) << sh;

            if (writes_ge) {
                /* Signed: the lane result is non-negative. Unsigned: an add
                 * carried out, or a subtract did not borrow. */
                bool set = sgn ? (sv >= 0)
                               : (sub ? (am >= bm)
                                      : (uv > (uint64_t)mask));
                if (byte) {
                    if (set) ge |= 1u << i;
                } else if (set) {
                    ge |= 3u << (i * 2u);
                }
            }
        }

        c->r[rd] = result;
        if (writes_ge)
            c->cpsr = (c->cpsr & ~(0xfu << 16)) | ((ge & 0xfu) << 16);
        return ARM_OK;
    }

    /*
     * SDIV / UDIV -- optional in ARMv7-A; absent on ARM1176 and Cortex-A8.
     *
     *   SDIV: cond 0111 0001 Rd 1111 Rm 0001 Rn   (0x0710f010)
     *   UDIV: cond 0111 0011 Rd 1111 Rm 0001 Rn   (0x0730f010)
     *
     * Note the operand placement differs from the usual data-processing shape:
     * Rd is at 19:16, Rm at 11:8 and Rn at 3:0, with 15:12 fixed to 1111.
     *
     * The gate is the point of this block. iPhone OS 3 code must keep taking an
     * undefined-instruction trap here, because that trap is what the harness
     * reports as a coverage gap; silently executing a division the real ARM1176
     * would have refused would hide a decode bug on the current target in order
     * to serve a future one.
     */
    /* Bit 21 selects unsigned, so it must be OUTSIDE the mask; bits 23 and 22
     * are zero in both encodings and stay inside it. */
    if ((insn & 0x0fd0f0f0u) == 0x0710f010u) {
        unsigned rd = (insn >> 16) & 0xfu;
        unsigned rm = (insn >> 8) & 0xfu;
        unsigned rn = insn & 0xfu;
        bool is_unsigned = (insn >> 21) & 1u;
        uint32_t n, m;

        if (!arm_arch_has_a32_divide(c->arch)) return ARM_UNDEFINED;
        /* ARM ARM DDI0406C A8-352/A8-868: any of Rd, Rn, Rm == PC is
         * UNPREDICTABLE. Refuse rather than read the pipelined PC. */
        if (rd == 15u || rn == 15u || rm == 15u) return ARM_UNDEFINED;

        n = c->r[rn];
        m = c->r[rm];
        if (m == 0u) {
            /* ARMv7-A division by zero yields zero. SCTLR.DZ is an ARMv7-R
             * control, not a switch on this application-profile core. */
            c->r[rd] = 0u;
        } else if (is_unsigned) {
            c->r[rd] = n / m;
        } else if (n == UINT32_C(0x80000000) && m == UINT32_C(0xffffffff)) {
            /* INT_MIN / -1 overflows a signed 32-bit result; the architecture
             * defines the answer as INT_MIN rather than trapping. Computing it
             * in C signed arithmetic would be undefined behaviour. */
            c->r[rd] = UINT32_C(0x80000000);
        } else {
            c->r[rd] = (uint32_t)((int32_t)n / (int32_t)m);
        }
        return ARM_OK;
    }

    /*
     * PKHBT and PKHTB — pack halfword.
     *
     *   cccc 0110 1000 nnnn dddd iiiii t01 mmmm      t: 0 = BT, 1 = TB
     *
     * WHY THIS IS HERE: r205 stopped on `PKHTB r4, r4, r3, ASR #16`
     * (0xe6844853) at 0x33922c78 in pid 38, roughly 340 M instructions after a
     * tap that opened Notes. Nothing before it had ever executed a media
     * instruction from this family, so the gap survived every earlier boot; it
     * is reached the moment userspace runs halfword-packing code.
     *
     * BT takes the BOTTOM halfword of Rn and the TOP of the shifted Rm; TB is
     * the reverse. The shift applies to Rm only, LSL for BT and ASR for TB, and
     * for TB an imm5 of zero encodes ASR #32 rather than no shift — an
     * arithmetic shift of 32 leaves every bit equal to the sign bit, which is
     * why it is computed rather than shifted (a C shift by 32 on a 32-bit type
     * is undefined behaviour).
     *
     * The halves are combined AFTER shifting, so nothing can bleed between them.
     */
    if ((insn & 0x0ff00030u) == 0x06800010u) {
        unsigned rn = (insn >> 16) & 0xfu;
        unsigned rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        unsigned imm5 = (insn >> 7) & 0x1fu;
        bool tb = ((insn >> 6) & 1u) != 0u;
        if (rd == 15u || rn == 15u || rm == 15u) return ARM_UNDEFINED;

        uint32_t n = reg_read(c, pc, rn);
        uint32_t m = reg_read(c, pc, rm);
        uint32_t shifted;
        if (tb) {
            /* ASR, with imm5 == 0 meaning #32: every bit becomes the sign. */
            shifted = imm5 ? (uint32_t)((int32_t)m >> imm5)
                           : (uint32_t)((int32_t)m >> 31);
            c->r[rd] = (n & 0xffff0000u) | (shifted & 0x0000ffffu);
        } else {
            shifted = imm5 ? (m << imm5) : m;
            c->r[rd] = (n & 0x0000ffffu) | (shifted & 0xffff0000u);
        }
        return ARM_OK;
    }

    /*
     * SEL — select bytes using the GE flags.
     *
     *   cccc 0110 1000 nnnn dddd 1111 1011 mmmm
     *
     * Implemented alongside PKH rather than after the next stop, for the reason
     * the parallel add/sub family above states: SEL is what READS the GE bits
     * those instructions write, so the producer being present and the consumer
     * trapping is a gap of exactly one instruction in the middle of working
     * code. Each GE bit picks one byte lane from Rn, otherwise from Rm.
     */
    if ((insn & 0x0ff00ff0u) == 0x06800fb0u) {
        unsigned rn = (insn >> 16) & 0xfu;
        unsigned rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        if (rd == 15u || rn == 15u || rm == 15u) return ARM_UNDEFINED;
        uint32_t n = reg_read(c, pc, rn), m = reg_read(c, pc, rm);
        uint32_t ge = (c->cpsr >> 16) & 0xfu;
        uint32_t out = 0u;
        for (unsigned lane = 0; lane < 4u; lane++) {
            uint32_t mask = UINT32_C(0xff) << (lane * 8u);
            out |= ((ge >> lane) & 1u) ? (n & mask) : (m & mask);
        }
        c->r[rd] = out;
        return ARM_OK;
    }

    /*
     * ARMv6 signed dual multiplies, and the rest of the multiply-accumulate
     * media space with them.
     *
     * r207 stopped on `SMLAD r8, r2, lr, r8` (0xe7088e12) at 0x33932dfc, one
     * billion instructions FURTHER than r205 reached -- so implementing PKH
     * bought real progress and then landed on the next member of the same
     * unimplemented space. Each of these costs a forty-minute run to discover
     * one at a time, which is precisely the argument the parallel add/sub
     * family above already makes for implementing a family together: the
     * neighbours differ only in how the lane products are reduced, so leaving
     * them to trap hides the next stop behind an identical shape.
     *
     * Four encodings, all with bit 4 set in the 011 space:
     *
     *   0x70  SMLAD SMUAD SMLSD SMUSD   dual 16x16, added or subtracted
     *   0x74  SMLALD SMLSLD             the same, accumulating into 64 bits
     *   0x75  SMMUL SMMLA SMMLS         32x32 keeping the TOP word
     *   0x78  USAD8 USADA8              sum of absolute byte differences
     *
     * Ra == 15 is what distinguishes the accumulating form from the plain one
     * (SMLAD/SMUAD, SMMLA/SMMUL, USADA8/USAD8); it is an encoding field, not a
     * register read, so it is tested before reading anything.
     *
     * Products are formed in int64 and narrowed once, so a lane can never carry
     * into its neighbour, and Q is set from whether the full-precision result
     * fitted -- sticky, never cleared here.
     */
    if ((insn & 0x0ff00090u) == 0x07000010u) {        /* SMLAD SMUAD SMLSD SMUSD */
        unsigned rd = (insn >> 16) & 0xfu, ra = (insn >> 12) & 0xfu;
        unsigned rm = (insn >> 8) & 0xfu, rn = insn & 0xfu;
        bool sub  = ((insn >> 6) & 1u) != 0u;
        bool swap = ((insn >> 5) & 1u) != 0u;
        if (rd == 15u || rm == 15u || rn == 15u) return ARM_UNDEFINED;
        uint32_t n = reg_read(c, pc, rn), m = reg_read(c, pc, rm);
        if (swap) m = (m >> 16) | (m << 16);          /* the X forms */
        int64_t p1 = (int64_t)(int16_t)(uint16_t)(n & 0xffffu) *
                     (int16_t)(uint16_t)(m & 0xffffu);
        int64_t p2 = (int64_t)(int16_t)(uint16_t)(n >> 16) *
                     (int16_t)(uint16_t)(m >> 16);
        int64_t acc = sub ? (p1 - p2) : (p1 + p2);
        if (ra != 15u) acc += (int64_t)(int32_t)reg_read(c, pc, ra);
        if (acc != (int64_t)(int32_t)acc) c->cpsr |= ARM_CPSR_Q;
        c->r[rd] = (uint32_t)((uint64_t)acc & UINT64_C(0xffffffff));
        return ARM_OK;
    }
    if ((insn & 0x0ff00090u) == 0x07400010u) {        /* SMLALD SMLSLD */
        unsigned rdhi = (insn >> 16) & 0xfu, rdlo = (insn >> 12) & 0xfu;
        unsigned rm = (insn >> 8) & 0xfu, rn = insn & 0xfu;
        bool sub  = ((insn >> 6) & 1u) != 0u;
        bool swap = ((insn >> 5) & 1u) != 0u;
        if (rdhi == 15u || rdlo == 15u || rm == 15u || rn == 15u ||
            rdhi == rdlo)
            return ARM_UNDEFINED;
        uint32_t n = reg_read(c, pc, rn), m = reg_read(c, pc, rm);
        if (swap) m = (m >> 16) | (m << 16);
        int64_t p1 = (int64_t)(int16_t)(uint16_t)(n & 0xffffu) *
                     (int16_t)(uint16_t)(m & 0xffffu);
        int64_t p2 = (int64_t)(int16_t)(uint16_t)(n >> 16) *
                     (int16_t)(uint16_t)(m >> 16);
        uint64_t wide = ((uint64_t)reg_read(c, pc, rdhi) << 32) |
                        reg_read(c, pc, rdlo);
        int64_t acc = (int64_t)wide + (sub ? (p1 - p2) : (p1 + p2));
        c->r[rdlo] = (uint32_t)((uint64_t)acc & UINT64_C(0xffffffff));
        c->r[rdhi] = (uint32_t)((uint64_t)acc >> 32);
        return ARM_OK;
    }
    if ((insn & 0x0ff00010u) == 0x07500010u) {        /* SMMUL SMMLA SMMLS */
        unsigned sel = (insn >> 6) & 3u;              /* 00 add, 11 subtract */
        if (sel != 0u && sel != 3u) return ARM_UNDEFINED;
        unsigned rd = (insn >> 16) & 0xfu, ra = (insn >> 12) & 0xfu;
        unsigned rm = (insn >> 8) & 0xfu, rn = insn & 0xfu;
        bool sub = (sel == 3u), round = ((insn >> 5) & 1u) != 0u;
        if (rd == 15u || rm == 15u || rn == 15u) return ARM_UNDEFINED;
        /* SMMUL has no accumulator and is the Ra == 15 encoding; SMMLS with
         * Ra == 15 is not an encoding at all. */
        if (sub && ra == 15u) return ARM_UNDEFINED;
        c->r[rd] = signed_highword(c->r[rn], c->r[rm],
                                  ra == 15u ? 0u : c->r[ra], sub, round);
        return ARM_OK;
    }
    if ((insn & 0x0ff000f0u) == 0x07800010u) {        /* USAD8 USADA8 */
        unsigned rd = (insn >> 16) & 0xfu, ra = (insn >> 12) & 0xfu;
        unsigned rm = (insn >> 8) & 0xfu, rn = insn & 0xfu;
        if (rd == 15u || rm == 15u || rn == 15u) return ARM_UNDEFINED;
        uint32_t n = reg_read(c, pc, rn), m = reg_read(c, pc, rm);
        uint32_t sum = (ra == 15u) ? 0u : reg_read(c, pc, ra);
        for (unsigned lane = 0; lane < 4u; lane++) {
            uint32_t a = (n >> (lane * 8u)) & 0xffu;
            uint32_t b = (m >> (lane * 8u)) & 0xffu;
            sum += (a > b) ? (a - b) : (b - a);   /* unsigned, so no negatives */
        }
        c->r[rd] = sum;
        return ARM_OK;
    }

    /*
     * SSAT / USAT -- signed input clamped to a signed or unsigned range.
     *
     *   cccc 0110 1u1 sssss dddd iiiii t01 nnnn
     *
     * Safari's pages view and SpringBoard's Spotlight transition independently
     * stopped at 0x3393d544 and 0x33932e54 on the same instruction word,
     * `USAT r3, #8, r6, ASR #14` (0xe6e83756). This was not a scheduler pause:
     * the media decoder deliberately reached its unsupported catch-all below.
     *
     * The source is shifted as a 32-bit value before saturation. For ASR an
     * imm5 of zero means #32; barrel_shift already implements that distinction.
     * SSAT encodes widths 1..32 as field+1, while USAT encodes 0..31 directly.
     * Saturation sets Q and a non-saturating operation leaves the sticky flag
     * alone. NZCV and GE are never changed.
     */
    if ((insn & 0x0fa00030u) == 0x06a00010u) {
        bool uns = ((insn >> 22) & 1u) != 0u;
        unsigned sat_field = (insn >> 16) & 0x1fu;
        unsigned rd = (insn >> 12) & 0xfu;
        unsigned imm5 = (insn >> 7) & 0x1fu;
        bool asr = ((insn >> 6) & 1u) != 0u;
        unsigned rn = insn & 0xfu;
        bool ignored_carry = false, saturated = false;
        uint32_t shifted;
        int64_t value;

        if (rd == 15u || rn == 15u) return ARM_UNDEFINED;
        shifted = barrel_shift(reg_read(c, pc, rn), asr ? 2u : 0u,
                               imm5, false, &ignored_carry);
        value = (shifted & UINT32_C(0x80000000))
              ? (int64_t)shifted - INT64_C(0x100000000)
              : (int64_t)shifted;
        c->r[rd] = uns
            ? unsigned_saturate(value, sat_field, &saturated)
            : signed_saturate(value, sat_field + 1u, &saturated);
        if (saturated) c->cpsr |= ARM_CPSR_Q;
        return ARM_OK;
    }

    /* SSAT16 / USAT16 apply the same rules independently to the two signed
     * halfwords in Rn. Their width fields are 1..16 (signed, field+1) and
     * 0..15 (unsigned, direct). Either lane saturating sets the shared Q bit. */
    if ((insn & 0x0fb00ff0u) == 0x06a00f30u) {
        bool uns = ((insn >> 22) & 1u) != 0u;
        unsigned sat_field = (insn >> 16) & 0xfu;
        unsigned rd = (insn >> 12) & 0xfu;
        unsigned rn = insn & 0xfu;
        bool saturated = false;
        uint32_t source, result = 0u;

        if (rd == 15u || rn == 15u) return ARM_UNDEFINED;
        source = reg_read(c, pc, rn);
        for (unsigned lane = 0; lane < 2u; lane++) {
            uint32_t raw = (source >> (lane * 16u)) & 0xffffu;
            int64_t value = (raw & 0x8000u)
                ? (int64_t)raw - INT64_C(0x10000) : (int64_t)raw;
            uint32_t clamped = uns
                ? unsigned_saturate(value, sat_field, &saturated)
                : signed_saturate(value, sat_field + 1u, &saturated);
            result |= (clamped & 0xffffu) << (lane * 16u);
        }
        c->r[rd] = result;
        if (saturated) c->cpsr |= ARM_CPSR_Q;
        return ARM_OK;
    }

    return ARM_UNDEFINED;                  /* remaining unimplemented media */
}

static arm_status_t exec_multiply(arm_cpu_t *c, uint32_t pc, uint32_t insn) {
    bool A  = (insn >> 21) & 1u;  /* accumulate (MLA) */
    bool S  = (insn >> 20) & 1u;
    unsigned rd = (insn >> 16) & 0xf; /* note: Rd/Rn fields are swapped vs data-proc */
    unsigned rn = (insn >> 12) & 0xf;
    unsigned rs = (insn >> 8)  & 0xf;
    unsigned rm = insn & 0xf;
    uint32_t res = reg_read(c, pc, rm) * reg_read(c, pc, rs);
    if (A) res += reg_read(c, pc, rn);
    c->r[rd] = res;
    if (S) {
        set_flag(c, ARM_CPSR_N, (res >> 31) & 1u);
        set_flag(c, ARM_CPSR_Z, res == 0);
        /* ARMv4 C is UNKNOWN: this functional model retains it. ARMv5+
         * requires C unchanged. V is unchanged in every supported profile. */
    }
    return ARM_OK;
}

/*
 * The 64-bit multiplies: UMULL, UMLAL, SMULL, SMLAL.
 *
 *   cccc 0000 1 Un A S hhhh llll ssss 1001 mmmm
 *
 * Bit 22 SELECTS SIGNED, not unsigned: 100=UMULL, 101=UMLAL, 110=SMULL,
 * 111=SMLAL for bits[23:21]. Getting that polarity backwards is invisible for
 * small operands and wrong only in the high word, which is exactly the sort of
 * error that shows up a long way from its cause. A accumulates into the existing
 * RdHi:RdLo. These are ordinary compiled code — a driver in the real 3.1.3
 * kernelcache stopped the boot dead on a plain UMULL — so the distinction
 * between signed and unsigned matters: doing the multiply in 64-bit unsigned
 * for both gives the right low word and a silently wrong high word.
 */
static arm_status_t exec_multiply_long(arm_cpu_t *c, uint32_t pc, uint32_t insn) {
    bool is_signed = (insn >> 22) & 1u;
    bool A = (insn >> 21) & 1u;
    bool S = (insn >> 20) & 1u;
    unsigned rdhi = (insn >> 16) & 0xfu;
    unsigned rdlo = (insn >> 12) & 0xfu;
    unsigned rs   = (insn >> 8)  & 0xfu;
    unsigned rm   = insn & 0xfu;

    /* PC as an operand or destination here is unpredictable, and RdHi must
     * differ from RdLo. Trap rather than invent a result. */
    if (rdhi == 15 || rdlo == 15 || rs == 15 || rm == 15 || rdhi == rdlo)
        return ARM_UNDEFINED;

    uint32_t a = reg_read(c, pc, rm), b = reg_read(c, pc, rs);
    uint64_t res;
    if (is_signed) {
        /* Sign-extend through int64 so the high word is right. */
        res = (uint64_t)((int64_t)(int32_t)a * (int64_t)(int32_t)b);
    } else {
        res = (uint64_t)a * (uint64_t)b;
    }
    if (A) res += ((uint64_t)c->r[rdhi] << 32) | (uint64_t)c->r[rdlo];

    c->r[rdlo] = (uint32_t)res;
    c->r[rdhi] = (uint32_t)(res >> 32);
    if (S) {
        set_flag(c, ARM_CPSR_N, (res >> 63) & 1u);
        set_flag(c, ARM_CPSR_Z, res == 0);
        /* ARMv5+ preserves C/V. For ARMv4's unpredictable C/V result,
         * this functional model retains their previous values as well. */
    }
    return ARM_OK;
}

/*
 * ARMv5TE signed halfword multiplies (ARM DDI 0100I A4.1.74, A4.1.77,
 * A4.1.79, A4.1.86, and A4.1.88).  These sit in the ARM data-processing
 * encoding space, so they must be decoded before the generic ALU path.
 *
 * Keep the conversions explicit instead of relying on implementation-defined
 * unsigned-to-signed casts or right-shifting a negative C value.  That matters
 * here because the portable core is also built by Apple's Clang for the app.
 */
static int64_t dsp_signed_half(uint32_t value, bool top) {
    uint32_t half = (value >> (top ? 16u : 0u)) & 0xffffu;
    return (half & 0x8000u) ? (int64_t)half - INT64_C(65536)
                            : (int64_t)half;
}

static uint32_t dsp_accumulate_word(arm_cpu_t *c, int64_t product,
                                    uint32_t accumulator) {
    int64_t sum = product + dsp_signed_word(accumulator);
    if (sum > INT32_MAX || sum < INT32_MIN)
        c->cpsr |= ARM_CPSR_Q;       /* Q is sticky; these instructions never clear it */
    return (uint32_t)sum;            /* architected modulo-2^32 result */
}

static arm_status_t exec_dsp_multiply(arm_cpu_t *c, uint32_t insn) {
    unsigned rd = (insn >> 16) & 0xfu;
    unsigned rn = (insn >> 12) & 0xfu;
    unsigned rs = (insn >> 8)  & 0xfu;
    unsigned rm = insn & 0xfu;
    bool x = (insn & (1u << 5)) != 0u;  /* top half of Rm */
    bool y = (insn & (1u << 6)) != 0u;  /* top half of Rs */

    /* SMLAxy Rd,Rm,Rs,Rn: signed halfword product plus signed word. */
    if ((insn & 0x0ff00090u) == 0x01000080u) {
        if (rd == 15u || rn == 15u || rs == 15u || rm == 15u)
            return ARM_UNDEFINED;
        int64_t product = dsp_signed_half(c->r[rm], x)
                        * dsp_signed_half(c->r[rs], y);
        c->r[rd] = dsp_accumulate_word(c, product, c->r[rn]);
        return ARM_OK;
    }

    /* SMLAWy Rd,Rm,Rs,Rn: bits[47:16] of word*halfword, then accumulate. */
    if ((insn & 0x0ff000b0u) == 0x01200080u) {
        if (rd == 15u || rn == 15u || rs == 15u || rm == 15u)
            return ARM_UNDEFINED;
        int64_t product = dsp_signed_word(c->r[rm])
                        * dsp_signed_half(c->r[rs], y);
        uint32_t upper = (uint32_t)((uint64_t)product >> 16);
        c->r[rd] = dsp_accumulate_word(c, dsp_signed_word(upper), c->r[rn]);
        return ARM_OK;
    }

    /* SMULWy Rd,Rm,Rs: the same word*halfword product, without accumulate. */
    if ((insn & 0x0ff0f0b0u) == 0x012000a0u) {
        if (rd == 15u || rs == 15u || rm == 15u)
            return ARM_UNDEFINED;
        int64_t product = dsp_signed_word(c->r[rm])
                        * dsp_signed_half(c->r[rs], y);
        c->r[rd] = (uint32_t)((uint64_t)product >> 16);
        return ARM_OK;
    }

    /* SMLALxy RdLo,RdHi,Rm,Rs: signed product added modulo 2^64. */
    if ((insn & 0x0ff00090u) == 0x01400080u) {
        unsigned rdhi = rd, rdlo = rn;
        if (rdhi == 15u || rdlo == 15u || rs == 15u || rm == 15u ||
            rdhi == rdlo)
            return ARM_UNDEFINED;

        /* Read the complete accumulator and both sources before either write:
         * ARM1176 permits a source to alias a destination. */
        uint64_t accumulator = ((uint64_t)c->r[rdhi] << 32) | c->r[rdlo];
        int64_t product = dsp_signed_half(c->r[rm], x)
                        * dsp_signed_half(c->r[rs], y);
        uint64_t result = accumulator + (uint64_t)product;
        c->r[rdlo] = (uint32_t)result;
        c->r[rdhi] = (uint32_t)(result >> 32);
        return ARM_OK;
    }

    /* SMULxy Rd,Rm,Rs: exact signed 16x16 -> signed 32-bit product. */
    if ((insn & 0x0ff0f090u) == 0x01600080u) {
        if (rd == 15u || rs == 15u || rm == 15u)
            return ARM_UNDEFINED;
        int64_t product = dsp_signed_half(c->r[rm], x)
                        * dsp_signed_half(c->r[rs], y);
        c->r[rd] = (uint32_t)product;
        return ARM_OK;
    }

    /* Includes SMUL/SMULW encodings whose SBZ field is non-zero. */
    return ARM_UNDEFINED;
}

/* ------------------------------------------------------------------- step */

/* ==================================================================== Thumb */
/*
 * The Thumb (16-bit) instruction set. iPhone OS userland — SpringBoard and
 * most of the frameworks — is Thumb-compiled for code density, so this is not
 * optional for reaching a home screen.
 *
 * Thumb reuses every helper above (barrel shifter, ALU flag logic, translated
 * memory accessors, exception entry), so semantics cannot drift between the two
 * instruction sets. Reading r15 in Thumb yields the instruction address + 4,
 * and with bit 1 cleared for PC-relative loads.
 */
#define TB(n)  ((insn >> (n)) & 7u)          /* 3-bit register field at bit n */

static arm_status_t thumb_step(arm_cpu_t *c, uint32_t pc, uint16_t insn,
                               uint32_t *next, bool *exception_taken) {
    const uint32_t pc4 = pc + 4;             /* r15 as read by the instruction */
    const bool setflags = !arm_arch_uses_thumb2_encoding(c->arch) ||
                          !(thumb_it_state(c) & 15u);

    switch (insn >> 12) {
    case 0x0: case 0x1: {
        if ((insn & 0xf800u) == 0x1800u) {   /* ADD/SUB register or 3-bit imm */
            unsigned rd = TB(0), rs = TB(3);
            uint32_t op2 = (insn & (1u << 10)) ? (uint32_t)TB(6) : c->r[TB(6)];
            c->r[rd] = (insn & (1u << 9)) ? alu_sub(c, c->r[rs], op2, 1, setflags)
                                          : alu_add(c, c->r[rs], op2, 0, setflags);
            return ARM_OK;
        }
        /* LSL/LSR/ASR by immediate */
        unsigned rd = TB(0), rs = TB(3), amount = (insn >> 6) & 0x1fu;
        unsigned type = (insn >> 11) & 3u;
        bool carry = get_flag(c, ARM_CPSR_C);
        uint32_t res = barrel_shift(c->r[rs], type, amount, false, &carry);
        c->r[rd] = res;
        alu_logic_flags(c, res, carry, setflags);
        return ARM_OK;
    }
    case 0x2: case 0x3: {                    /* MOV/CMP/ADD/SUB 8-bit immediate */
        unsigned rd = (insn >> 8) & 7u;
        uint32_t imm = insn & 0xffu;
        switch ((insn >> 11) & 3u) {
            case 0: c->r[rd] = imm; alu_logic_flags(c, imm, get_flag(c, ARM_CPSR_C), setflags); break;
            case 1: alu_sub(c, c->r[rd], imm, 1, true); break;              /* CMP */
            case 2: c->r[rd] = alu_add(c, c->r[rd], imm, 0, setflags); break;
            default: c->r[rd] = alu_sub(c, c->r[rd], imm, 1, setflags); break;
        }
        return ARM_OK;
    }
    case 0x4: {
        if ((insn & 0xfc00u) == 0x4000u) {   /* ALU operations */
            unsigned rd = TB(0), rs = TB(3);
            uint32_t a = c->r[rd], b = c->r[rs];
            bool carry = get_flag(c, ARM_CPSR_C);
            switch ((insn >> 6) & 0xfu) {
                case 0x0: c->r[rd] = a & b; alu_logic_flags(c, c->r[rd], carry, setflags); break; /* AND */
                case 0x1: c->r[rd] = a ^ b; alu_logic_flags(c, c->r[rd], carry, setflags); break; /* EOR */
                case 0x2: c->r[rd] = barrel_shift(a, 0, b & 0xffu, true, &carry);
                          alu_logic_flags(c, c->r[rd], carry, setflags); break;               /* LSL */
                case 0x3: c->r[rd] = barrel_shift(a, 1, b & 0xffu, true, &carry);
                          alu_logic_flags(c, c->r[rd], carry, setflags); break;               /* LSR */
                case 0x4: c->r[rd] = barrel_shift(a, 2, b & 0xffu, true, &carry);
                          alu_logic_flags(c, c->r[rd], carry, setflags); break;               /* ASR */
                case 0x5: c->r[rd] = alu_add(c, a, b, get_flag(c, ARM_CPSR_C), setflags); break; /* ADC */
                case 0x6: c->r[rd] = alu_sub(c, a, b, get_flag(c, ARM_CPSR_C), setflags); break; /* SBC */
                case 0x7: c->r[rd] = barrel_shift(a, 3, b & 0xffu, true, &carry);
                          alu_logic_flags(c, c->r[rd], carry, setflags); break;               /* ROR */
                case 0x8: alu_logic_flags(c, a & b, carry, true); break;                      /* TST */
                case 0x9: c->r[rd] = alu_sub(c, 0, b, 1, setflags); break;                    /* NEG */
                case 0xa: alu_sub(c, a, b, 1, true); break;                                   /* CMP */
                case 0xb: alu_add(c, a, b, 0, true); break;                                   /* CMN */
                case 0xc: c->r[rd] = a | b; alu_logic_flags(c, c->r[rd], carry, setflags); break; /* ORR */
                case 0xd: c->r[rd] = a * b;
                          alu_logic_flags(c, c->r[rd], carry, setflags); break;               /* MUL */
                case 0xe: c->r[rd] = a & ~b; alu_logic_flags(c, c->r[rd], carry, setflags); break; /* BIC */
                default:  c->r[rd] = ~b; alu_logic_flags(c, c->r[rd], carry, setflags); break; /* MVN */
            }
            return ARM_OK;
        }
        if ((insn & 0xfc00u) == 0x4400u) {   /* Hi-register ops and BX/BLX */
            unsigned rd = (unsigned)TB(0) | ((insn >> 4) & 8u);
            unsigned rs = (unsigned)TB(3) | ((insn >> 3) & 8u);
            uint32_t sv = (rs == 15) ? pc4 : c->r[rs];
            switch ((insn >> 8) & 3u) {
                case 0:                                        /* ADD */
                    /* Reading R15 in Thumb state yields the instruction's
                     * address + 4 (A6.1.2), which is what pc4 holds. r[15] is
                     * still the raw instruction address here — arm_step does
                     * not write it until after this returns — so using it
                     * branches four bytes short. The sibling CMP and MOV cases
                     * below already use pc4/sv correctly; this one did not. */
                    if (rd == 15) *next = ((pc4 + sv) & ~1u);
                    else c->r[rd] += sv;
                    return ARM_OK;
                case 1: alu_sub(c, (rd == 15) ? pc4 : c->r[rd], sv, 1, true); return ARM_OK; /* CMP */
                case 2:                                        /* MOV */
                    if (rd == 15) *next = sv & ~1u;
                    else c->r[rd] = sv;
                    return ARM_OK;
                default:                                       /* BX / BLX */
                    if ((insn & (1u << 7)) && rs == 15u)
                        return ARM_UNDEFINED;                    /* BLX pc */
                    if ((sv & 3u) == 2u) return ARM_UNDEFINED;
                    if (insn & (1u << 7)) c->r[14] = (pc + 2) | 1u;   /* BLX */
                    if (!(sv & 1u)) c->cpsr &= ~ARM_CPSR_T;           /* back to ARM */
                    *next = sv & ~1u;
                    return ARM_OK;
            }
        }
        /* PC-relative load: LDR Rd,[PC,#imm8*4] — PC is word-aligned first. */
        unsigned rd = (insn >> 8) & 7u;
        uint32_t addr = (pc4 & ~3u) + ((insn & 0xffu) << 2);
        uint32_t v = mem_r32(c, addr);
        if (c->abort_pending) return ARM_OK;
        c->r[rd] = v;
        return ARM_OK;
    }
    case 0x5: {
        unsigned rd = TB(0), rb = TB(3), ro = TB(6);
        uint32_t addr = c->r[rb] + c->r[ro];
        if (insn & (1u << 9)) {              /* sign-extended byte/halfword */
            uint32_t v;
            unsigned op = (insn >> 10) & 3u;
            if (op != 1u && legacy_halfword_unpredictable(c, addr))
                return ARM_UNDEFINED;
            switch (op) {
                case 0:
                    mem_w16(c, addr, (uint16_t)c->r[rd]);            /* STRH  */
                    return ARM_OK;
                case 1:
                    v = (uint32_t)(int32_t)(int8_t)mem_r8(c, addr);  /* LDRSB */
                    break;
                case 2:
                    v = mem_r16(c, addr);                            /* LDRH  */
                    break;
                default:
                    v = (uint32_t)(int32_t)(int16_t)mem_r16(c, addr);/* LDRSH */
                    break;
            }
            if (c->abort_pending) return ARM_OK;
            c->r[rd] = v;
            return ARM_OK;
        }
        bool load = (insn >> 11) & 1u, byte = (insn >> 10) & 1u;
        if (load) {
            uint32_t v = byte ? mem_r8(c, addr) : mem_r32(c, addr);
            if (c->abort_pending) return ARM_OK;
            c->r[rd] = v;
        } else {
            if (byte) mem_w8(c, addr, (uint8_t)c->r[rd]);
            else      mem_w32(c, addr, c->r[rd]);
        }
        return ARM_OK;
    }
    case 0x6: case 0x7: {                    /* load/store word or byte, imm5 */
        unsigned rd = TB(0), rb = TB(3), off = (insn >> 6) & 0x1fu;
        bool byte = (insn >> 12) & 1u, load = (insn >> 11) & 1u;
        uint32_t addr = c->r[rb] + (byte ? off : (off << 2));
        if (load) {
            uint32_t v = byte ? mem_r8(c, addr) : mem_r32(c, addr);
            if (c->abort_pending) return ARM_OK;
            c->r[rd] = v;
        } else {
            if (byte) mem_w8(c, addr, (uint8_t)c->r[rd]);
            else      mem_w32(c, addr, c->r[rd]);
        }
        return ARM_OK;
    }
    case 0x8: {                              /* load/store halfword, imm5 */
        unsigned rd = TB(0), rb = TB(3);
        uint32_t addr = c->r[rb] + (((insn >> 6) & 0x1fu) << 1);
        if (legacy_halfword_unpredictable(c, addr)) return ARM_UNDEFINED;
        if (insn & (1u << 11)) {
            uint32_t v = mem_r16(c, addr);
            if (c->abort_pending) return ARM_OK;
            c->r[rd] = v;
        } else {
            mem_w16(c, addr, (uint16_t)c->r[rd]);
        }
        return ARM_OK;
    }
    case 0x9: {                              /* SP-relative load/store */
        unsigned rd = (insn >> 8) & 7u;
        uint32_t addr = c->r[13] + ((insn & 0xffu) << 2);
        if (insn & (1u << 11)) {
            uint32_t v = mem_r32(c, addr);
            if (c->abort_pending) return ARM_OK;
            c->r[rd] = v;
        } else {
            mem_w32(c, addr, c->r[rd]);
        }
        return ARM_OK;
    }
    case 0xa: {                              /* ADD Rd, PC/SP, #imm8*4 */
        unsigned rd = (insn >> 8) & 7u;
        uint32_t imm = (insn & 0xffu) << 2;
        c->r[rd] = (insn & (1u << 11)) ? c->r[13] + imm : (pc4 & ~3u) + imm;
        return ARM_OK;
    }
    case 0xb: {
        if ((insn & 0xff00u) == 0xbf00u && arm_arch_uses_thumb2_encoding(c->arch)) {
            unsigned mask = insn & 15u, condition = (insn >> 4) & 15u;
            if (!mask) {
                if (condition == 3u) return exec_a8_wfi(c); /* WFI T1 */
                return condition == 0u ? ARM_OK : ARM_UNDEFINED; /* NOP, other hints separate */
            }
            if ((thumb_it_state(c) & 15u) || condition == 15u ||
                (condition == 14u && (mask & (mask - 1u))))
                return ARM_UNDEFINED;
            thumb_set_it_state(c, insn & 0xffu);
            return ARM_OK;
        }
        /* CBZ/CBNZ, ARMv6T2 and later (DDI0406C.b A8.8.29). The split
         * immediate is unsigned and the comparison neither reads nor
         * changes flags. ITSTATE[3:0] must be zero for these instructions. */
        if ((insn & 0xf500u) == 0xb100u) {
            if (!arm_arch_uses_thumb2_encoding(c->arch) || (c->cpsr & 0x06000c00u))
                return ARM_UNDEFINED;
            uint32_t offset = ((insn & 0x200u) >> 3) | ((insn & 0xf8u) >> 2);
            bool nonzero = (insn & 0x800u) != 0u;
            if ((c->r[insn & 7u] != 0u) == nonzero) *next = pc4 + offset;
            return ARM_OK;
        }
        if ((insn & 0xff00u) == 0xb000u) {   /* ADD/SUB SP, #imm7*4 */
            uint32_t imm = (insn & 0x7fu) << 2;
            c->r[13] = (insn & (1u << 7)) ? c->r[13] - imm : c->r[13] + imm;
            return ARM_OK;
        }
        if ((insn & 0xf600u) == 0xb400u) {   /* PUSH / POP */
            uint32_t list = insn & 0xffu;
            bool load = (insn >> 11) & 1u, extra = (insn >> 8) & 1u;
            if (list == 0u && !extra) return ARM_UNDEFINED;
            unsigned n = extra ? 1u : 0u;
            for (unsigned i = 0; i < 8; i++) if (list & (1u << i)) n++;
            if (load) {                       /* POP: ascending from SP */
                uint32_t old_sp = c->r[13], addr = old_sp, loaded[8];
                uint32_t pcv = 0;
                if (!prepare_multiword_address(c, &addr, 4u, false))
                    return ARM_OK;
                for (unsigned i = 0; i < 8; i++) {
                    if (!(list & (1u << i))) continue;
                    loaded[i] = mem_r32(c, addr);
                    if (c->abort_pending) return ARM_OK;
                    addr += 4u;
                }
                if (extra) {
                    pcv = mem_r32(c, addr);
                    if (c->abort_pending) return ARM_OK;
                    if ((pcv & 3u) == 2u) return ARM_UNDEFINED;
                }
                for (unsigned i = 0; i < 8; i++) if (list & (1u << i)) c->r[i] = loaded[i];
                c->r[13] = old_sp + 4u * n;
                if (extra) {                  /* POP {..,pc} may switch to ARM */
                    if (!(pcv & 1u)) c->cpsr &= ~ARM_CPSR_T;
                    *next = pcv & ~1u;
                }
            } else {                          /* PUSH: descending, LR pushed last */
                uint32_t new_sp = c->r[13] - 4u * n, addr = new_sp;
                if (!prepare_multiword_address(c, &addr, 4u, true))
                    return ARM_OK;
                for (unsigned i = 0; i < 8; i++) {
                    if (!(list & (1u << i))) continue;
                    mem_w32(c, addr, c->r[i]);
                    if (c->abort_pending) return ARM_OK;
                    addr += 4;
                }
                if (extra) { mem_w32(c, addr, c->r[14]); if (c->abort_pending) return ARM_OK; }
                c->r[13] = new_sp;
            }
            return ARM_OK;
        }
        /* ARMv6 Thumb extend and byte-reverse group. Real Apple LLB reaches
         * UXTB within a few thousand instructions, so these are not optional. */
        if ((insn & 0xff00u) == 0xb200u) {            /* SXTH/SXTB/UXTH/UXTB */
            unsigned rd = TB(0);
            uint32_t v = c->r[TB(3)];
            switch ((insn >> 6) & 3u) {
                case 0: c->r[rd] = (uint32_t)(int32_t)(int16_t)(uint16_t)v; break; /* SXTH */
                case 1: c->r[rd] = (uint32_t)(int32_t)(int8_t)(uint8_t)v;   break; /* SXTB */
                case 2: c->r[rd] = v & 0xffffu;                            break; /* UXTH */
                default: c->r[rd] = v & 0xffu;                             break; /* UXTB */
            }
            return ARM_OK;
        }
        if ((insn & 0xff00u) == 0xba00u) {            /* REV/REV16/REVSH */
            unsigned rd = TB(0);
            uint32_t v = c->r[TB(3)];
            switch ((insn >> 6) & 3u) {
                case 0:                                                    /* REV */
                    c->r[rd] = ((v & 0xffu) << 24) | ((v & 0xff00u) << 8)
                             | ((v >> 8) & 0xff00u) | ((v >> 24) & 0xffu);
                    break;
                case 1:                                                    /* REV16 */
                    c->r[rd] = ((v & 0x00ffu) << 8)  | ((v & 0xff00u) >> 8)
                             | ((v & 0x00ff0000u) << 8) | ((v & 0xff000000u) >> 8);
                    break;
                case 3: {                                                  /* REVSH */
                    uint16_t h = (uint16_t)(((v & 0xffu) << 8) | ((v >> 8) & 0xffu));
                    c->r[rd] = (uint32_t)(int32_t)(int16_t)h;
                    break;
                }
                default: return ARM_UNDEFINED;
            }
            return ARM_OK;
        }
        /* CPS: 1011 0110 011 im 0 A I F. Like the ARM form it is a no-op in
         * User mode — see the ARM encoding for why that matters. */
        if ((insn & 0xffe0u) == 0xb660u) {
            bool disable = (insn >> 4) & 1u;
            if (!cpu_is_priv(c)) return ARM_OK;
            if (insn & (1u << 2)) set_flag(c, ARM_CPSR_A, disable);
            if (insn & (1u << 1)) set_flag(c, ARM_CPSR_I, disable);
            if (insn & (1u << 0)) set_flag(c, ARM_CPSR_F, disable);
            return ARM_OK;
        }
        /* SETEND, Thumb encoding: 1011 0110 0101 0E00. Same reasoning as the
         * ARM form — LE is a genuine no-op for a little-endian machine, BE
         * keeps trapping because we do not model a big-endian data path and
         * honouring it would corrupt every subsequent load. */
        if ((insn & 0xfff7u) == 0xb650u) {
            if (insn & (1u << 3)) return ARM_UNDEFINED;   /* SETEND BE */
            return ARM_OK;
        }
        return ARM_UNDEFINED;                 /* BKPT and friends: still trap */
    }
    case 0xc: {                              /* STMIA / LDMIA Rb!, {rlist} */
        unsigned rb = (insn >> 8) & 7u;
        uint32_t list = insn & 0xffu, base = c->r[rb], addr = base;
        if (list == 0) return ARM_UNDEFINED;
        unsigned n = 0u;
        for (unsigned i = 0; i < 8; i++) if (list & (1u << i)) n++;
        bool load = (insn & (1u << 11)) != 0u;
        if (!load && (list & (1u << rb)) != 0u) {
            uint32_t lower = rb == 0u ? 0u : ((1u << rb) - 1u);
            if ((list & lower) != 0u) return ARM_UNDEFINED;
        }
        if (!prepare_multiword_address(c, &addr, 4u, !load)) return ARM_OK;
        if (load) {
            uint32_t loaded[8];
            for (unsigned i = 0; i < 8; i++) {
                if (!(list & (1u << i))) continue;
                loaded[i] = mem_r32(c, addr);
                if (c->abort_pending) return ARM_OK;
                addr += 4;
            }
            for (unsigned i = 0; i < 8; i++) if (list & (1u << i)) c->r[i] = loaded[i];
            if (!(list & (1u << rb))) c->r[rb] = base + 4u * n;
        } else {
            for (unsigned i = 0; i < 8; i++) {
                if (!(list & (1u << i))) continue;
                mem_w32(c, addr, c->r[i]);
                if (c->abort_pending) return ARM_OK;
                addr += 4;
            }
            c->r[rb] = base + 4u * n;
        }
        return ARM_OK;
    }
    case 0xd: {
        unsigned cond = (insn >> 8) & 0xfu;
        if (cond == 0xf) {                   /* SWI */
            arm_svc_result_t result =
                privileged_svc_result(c, pc, (uint32_t)insn);
            if (result == ARM_SVC_ERROR) return ARM_HALT;
            if (result == ARM_SVC_REDIRECTED)
                *next = c->r[15];
            else if (result != ARM_SVC_HANDLED) {
                /* SVC returns to the next instruction, unlike a retrying
                 * fault. Save the advanced IT state before handler entry. */
                if (arm_arch_uses_thumb2_encoding(c->arch))
                    thumb_advance_it(c, thumb_it_state(c));
                take_exception(c, ARM_VEC_SWI, ARM_MODE_SVC, pc + 2, false, next);
                *exception_taken = true;
            }
            return ARM_OK;
        }
        if (cond == 0xe) return ARM_UNDEFINED;   /* permanently undefined */
        if (arm_cond_passed(c, cond))
            *next = pc4 + ((uint32_t)(int32_t)(int8_t)(insn & 0xffu) << 1);
        return ARM_OK;
    }
    case 0xe: {
        /*
         * 0xE000-0xE7FF is an unconditional branch, but 0xE800-0xEFFF is the
         * SECOND half of a BLX pair, which returns to ARM state. Treating the
         * whole 0xExxx range as a branch sends BLX to a garbage address — real
         * XNU hit this and ended up executing a table of pointers as code.
         */
        if (insn & 0x0800u) {                /* BLX suffix: back to ARM */
            uint32_t target = (c->r[14] + ((uint32_t)(insn & 0x7ffu) << 1)) & ~3u;
            c->r[14] = (pc + 2) | 1u;        /* return address, Thumb bit set */
            c->cpsr &= ~ARM_CPSR_T;
            *next = target;
            return ARM_OK;
        }
        int32_t off = (int32_t)((uint32_t)(insn & 0x7ffu) << 21) >> 20;  /* sign-extend, <<1 */
        *next = pc4 + (uint32_t)off;
        return ARM_OK;
    }
    default: {                               /* 0xf: BL/BLX, a 32-bit pair */
        if (!(insn & (1u << 11))) {          /* first half: LR = PC + (off<<12) */
            int32_t off = (int32_t)((uint32_t)(insn & 0x7ffu) << 21) >> 9;
            c->r[14] = pc4 + (uint32_t)off;
            return ARM_OK;
        }
        uint32_t target = c->r[14] + ((uint32_t)(insn & 0x7ffu) << 1);
        c->r[14] = (pc + 2) | 1u;            /* return address, Thumb bit set */
        *next = target & ~1u;
        return ARM_OK;
    }
    }
}

#undef TB

/* Instructions whose placement in IT is constrained independently of the
 * condition result. Unsupported BKPT remains unconditional in the dispatcher.
 * Add future PC-writing decoder families here when their execution is added. */
static bool thumb_it_placement(unsigned state, uint16_t first, uint16_t second,
                                bool wide) {
    if (!(state & 15u)) return state == 0u;
    if ((state >> 4) == 15u || ((state >> 4) == 14u && (state & (state - 1u) & 15u)))
        return false;
    bool last = (state & 7u) == 0u;
    if (!wide) {
        if (((first & 0xff00u) == 0xbf00u && (first & 15u)) ||
            (first & 0xf500u) == 0xb100u || (first & 0xffe0u) == 0xb660u ||
            (first & 0xfff7u) == 0xb650u ||
            ((first & 0xf000u) == 0xd000u && (first & 0x0f00u) < 0x0e00u))
            return false;
        if ((first & 0xf800u) == 0xe000u || (first & 0xff00u) == 0xbd00u)
            return last;
        if ((first & 0xfc00u) == 0x4400u) {
            unsigned op = (first >> 8) & 3u;
            unsigned rd = (first & 7u) | ((first >> 4) & 8u);
            if (op == 3u || (op != 1u && rd == 15u)) return last;
        }
    } else {
        if ((first & 0xf800u) == 0xf000u && (second & 0x8000u)) {
            if ((second & 0xd000u) != 0x8000u) return last; /* B/BL/BLX */
            if (((first >> 6) & 15u) < 14u) return false;  /* conditional B */
        }
        if (((first & 0xfff0u) == 0xf8d0u || (first & 0xfff0u) == 0xf850u) &&
            (second >> 12) == 15u) {
            /* Nonliteral LDRT forbids Rt=PC inside ConditionPassed; it is
             * not a branch. Rn=PC still selects the ordinary literal load. */
            bool unpriv = (first & 0xfff0u) == 0xf850u &&
                          (first & 15u) != 15u && (second & 0xf00u) == 0xe00u;
            if (!unpriv) return last;
        }
        if ((first & 0xfff0u) == 0xe8d0u && (second & 0xffe0u) == 0xf000u)
            return last; /* TBB/TBH */
        if (((first & 0xffc0u) == 0xe880u || (first & 0xffc0u) == 0xe900u) &&
            (first & 0x10u) && (second & 0x8000u))
            return last;
    }
    return true;
}

static arm_status_t thumb_load_small(arm_cpu_t *c, uint32_t address, unsigned rt,
                                     bool half, bool sign) {
    if (half && (c->cpsr & ARM_CPSR_E)) return ARM_UNDEFINED;
    uint32_t value = half ? mem_r16(c, address) : mem_r8(c, address);
    if (c->abort_pending) return ARM_OK;
    if (sign) value = half ? (uint32_t)(int32_t)(int16_t)value : (uint32_t)(int32_t)(int8_t)value;
    c->r[rt] = value;
    return ARM_OK;
}

static arm_status_t thumb_load_word(arm_cpu_t *c, uint32_t address, unsigned rt,
                                    uint32_t *next) {
    if (rt == 15u && (address & 3u)) {
        if (!(c->cp15.sctlr & ARM_SCTLR_A)) return ARM_UNDEFINED;
        note_alignment_abort(c, address, false);
        return ARM_OK;
    }
    uint32_t value = mem_r32(c, address);
    if (c->abort_pending) return ARM_OK;
    if (rt == 15u && (value & 3u) == 2u) return ARM_UNDEFINED;
    if (rt == 15u) {
        set_flag(c, ARM_CPSR_T, (value & 1u) != 0u);
        *next = value & ~1u;
    } else {
        c->r[rt] = value;
    }
    return ARM_OK;
}

/* A8 exclusives use one monitor across ARM and Thumb. Only Normal memory is
 * prepared: Device/SO exclusives need explicit implementation support
 * (DDI0406C.b A3.4.5). DDI0344K 8.5.2 requires a cleared local monitor to
 * fail before translation, unlike the ARM1176 word-store path below.
 *
 * The interpreter and bus complete synchronously, with no second guest
 * observer between the two words of a doubleword transfer. A checked host
 * failure stops the machine; completed physical writes remain for an explicit
 * retry, while registers and the monitor retain their pre-instruction state.
 * This is not a DMA or multiprocessor global-monitor implementation. */
static arm_status_t exec_a8_exclusive(arm_cpu_t *c, uint32_t insn, bool thumb) {
    unsigned rn, rt, rt2 = 0u, rd = 0u, size, offset = 0u;
    bool load;
    if (thumb) {
        unsigned first = insn >> 16, second = insn & 0xffffu;
        rn = first & 15u; rt = second >> 12; load = (first & 0x10u) != 0u;
        if (!(first & 0x80u)) { /* LDREX/STREX T1: scaled imm8 */
            size = 4u; offset = (second & 255u) << 2; rd = (second >> 8) & 15u;
            if (load && rd != 15u) return ARM_UNDEFINED;
        } else {
            unsigned op = (second >> 4) & 15u;
            size = op == 4u ? 1u : op == 5u ? 2u : 8u;
            rt2 = (second >> 8) & 15u; rd = second & 15u;
            if ((load && rd != 15u) || (size != 8u && rt2 != 15u)) return ARM_UNDEFINED;
        }
        if (rt == 13u || (size == 8u && (rt2 == 13u || rt2 == 15u || (load && rt == rt2))) ||
            (!load && rd == 13u)) return ARM_UNDEFINED;
    } else {
        static const unsigned sizes[] = {4u,8u,1u,2u};
        rn = (insn >> 16) & 15u; load = (insn & (1u << 20)) != 0u;
        size = sizes[(insn >> 21) & 3u]; rd = (insn >> 12) & 15u;
        rt = load ? rd : insn & 15u; rt2 = rt + 1u;
        if ((insn & 0xf00u) != 0xf00u || (load && (insn & 15u) != 15u) ||
            (size == 8u && ((rt & 1u) || rt == 14u))) return ARM_UNDEFINED;
    }
    if (rn == 15u || rt == 15u || (!load && (rd == 15u || rd == rn || rd == rt || (size == 8u && rd == rt2))))
        return ARM_UNDEFINED;
    if (!load && !c->excl_valid) { c->r[rd] = 1u; return ARM_OK; }
    if (size != 1u && (c->cpsr & ARM_CPSR_E)) return ARM_UNDEFINED;
    uint32_t address = c->r[rn] + offset;
    if (address & (size - 1u)) {
        note_alignment_abort(c, address, !load);
        return ARM_OK;
    }
    uint32_t pa;
    arm_memory_type_t type;
    uint32_t fsr = arm_mmu_translate_type(c, address, load ? ARM_ACCESS_READ : ARM_ACCESS_WRITE,
                                          cpu_is_priv(c), &pa, &type);
    if (fsr) { note_abort(c, fsr, address); return ARM_OK; }
    if (type != ARM_MEMORY_NORMAL) return ARM_UNDEFINED;
    /* Natural alignment keeps every supported width in one translation page.
     * Address/size mismatches can fail; only matching pairs are guaranteed by
     * A3.4.5. A physical tag also prevents a remap from reusing an old claim. */
    if (!load) {
        bool pass = c->excl_addr == pa && c->a8_excl_size == size;
        if (pass) {
            if (size == 1u) c->bus->write8(c->bus->ctx, pa, (uint8_t)c->r[rt]);
            else if (size == 2u) c->bus->write16(c->bus->ctx, pa, (uint16_t)c->r[rt]);
            else c->bus->write32(c->bus->ctx, pa, c->r[rt]);
            if (note_bus_failure(c, address)) return ARM_OK;
            if (size == 8u) {
                c->bus->write32(c->bus->ctx, pa + 4u, c->r[rt2]);
                if (note_bus_failure(c, address + 4u)) return ARM_OK;
            }
        }
        c->r[rd] = pass ? 0u : 1u;
        c->excl_valid = false;
    } else {
        uint32_t lo = size == 1u ? c->bus->read8(c->bus->ctx, pa) : size == 2u ?
            c->bus->read16(c->bus->ctx, pa) : c->bus->read32(c->bus->ctx, pa), hi = 0u;
        if (note_bus_failure(c, address)) return ARM_OK;
        if (size == 8u) {
            hi = c->bus->read32(c->bus->ctx, pa + 4u);
            if (note_bus_failure(c, address + 4u)) return ARM_OK;
        }
        c->r[rt] = lo;
        if (size == 8u) c->r[rt2] = hi;
        c->excl_addr = pa; c->a8_excl_size = (uint8_t)size; c->excl_valid = true;
    }
    return ARM_OK;
}

static arm_status_t thumb32_step(arm_cpu_t *c, uint32_t pc, uint16_t first,
                                 uint16_t second, uint32_t *next) {
    if (first == 0xf3afu && second == 0x8003u) return exec_a8_wfi(c); /* WFI T2 */
    if (first == 0xf3bfu && second == 0x8f2fu) { /* CLREX T1, A8.8.32 */
        if (c->arch != ARM_ARCH_V7_CORTEX_A8) return ARM_UNDEFINED;
        c->excl_valid = false;
        return ARM_OK;
    }
    /* DSB/DMB/ISB T1 (DDI0406C.b A8.8.43/44/53), including reserved
     * options as full-system operations. The dispatcher has checked IT and
     * the ARMv7 wide framing. As in A32, bus accesses/CP15 changes complete
     * synchronously and the next step reads current instruction bytes. */
    uint16_t barrier = second & 0xfff0u;
    if (first == 0xf3bfu && (barrier == 0x8f40u || barrier == 0x8f50u || barrier == 0x8f60u))
        return ARM_OK;
    uint32_t insn = ((uint32_t)first << 16) | second;
    if ((first & 0xffe0u) == 0xe840u ||
        ((first & 0xffe0u) == 0xe8c0u &&
         ((second & 0xf0u) == 0x40u || (second & 0xf0u) == 0x50u || (second & 0xf0u) == 0x70u))) {
        if (c->arch != ARM_ARCH_V7_CORTEX_A8) return ARM_UNDEFINED;
        return exec_a8_exclusive(c, insn, true);
    }
    if (a8_neon_single_elements_space(c, insn)) return exec_a8_neon_single_elements(c, insn);
    if (a8_neon_replicate_space(c, insn)) return exec_a8_neon_replicate(c, insn);
    if (a8_neon_lane_space(c, insn)) return exec_a8_neon_lane(c, insn);
    if (a8_neon_pairs_space(c, insn)) return exec_a8_neon_pairs(c, insn);
    if (a8_neon_bitwise_space(c, insn)) return exec_a8_neon_bitwise(c, insn);
    if (a8_neon_immediate_space(c, insn)) return exec_a8_neon_immediate(c, insn);
    if (a8_neon_multiply_space(c, insn)) return exec_a8_neon_multiply(c, insn);
    if (a8_neon_add_space(c, insn)) return exec_a8_neon_add(c, insn);
    if (a8_neon_int_addsub_space(c, insn)) return exec_a8_neon_int_addsub(c, insn);
    if (a8_neon_shift_imm_space(c, insn)) return exec_a8_neon_shift_imm(c, insn);
    if (a8_neon_macc_space(c, insn)) return exec_a8_neon_macc(c, insn);
    if (a8_neon_by_scalar_space(c, insn)) return exec_a8_neon_by_scalar(c, insn);
    if (a8_neon_integer_space(c, insn)) return exec_a8_neon_integer(c, insn);
    if (a8_neon_minmax_space(c, insn)) return exec_a8_neon_minmax(c, insn);
    if (a8_neon_compare_ge_space(c, insn)) return exec_a8_neon_compare_ge(c, insn);
    if (a8_neon_compare_zero_space(c, insn)) return exec_a8_neon_compare_zero(c, insn);
    if (a8_neon_recip_estimate_space(c, insn)) return exec_a8_neon_reciprocal(c, insn, false);
    if (a8_neon_recip_step_space(c, insn)) return exec_a8_neon_reciprocal(c, insn, true);
    if (a8_neon_extract_space(c, insn)) return exec_a8_neon_extract(c, insn);
    if (a8_neon_reverse_space(c, insn)) return exec_a8_neon_reverse(c, insn);
    if (a8_neon_sign_space(c, insn)) return exec_a8_neon_sign(c, insn);
    if (a8_neon_transpose_space(c, insn)) return exec_a8_neon_transpose(c, insn);
    if (a8_neon_zip_space(c, insn)) return exec_a8_neon_zip(c, insn);
    if (c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn >> 28) == 0xeu &&
        (vfp_is_system_transfer(insn) || vfp_is_core_transfer(insn) ||
         vfp_is_memory_transfer(insn) || vfp_is_bitwise_data(insn) || vfp_is_compare_data(insn) ||
         vfp_is_add_sub_data(insn) || vfp_is_multiply_data(insn) || vfp_is_divide_data(insn) || vfp_is_sqrt_data(insn) ||
         vfp_is_precision_data(insn) || vfp_is_integer_data(insn) || vfp_is_macc_data(insn)))
        return vfp_execute(c, pc, insn, &g_vfp_bus);
    /* MCR/MRC T1 (DDI0406C.b A8.8.98/107): CP15 uses the A32 fields,
     * but Thumb forbids Rt=SP. This route covers Cortex-A8's checked CP15
     * bank; Swift CP15 remains separate work. MCR2/MRC2 to CP15
     * are undefined (B3.15.2) and must not alias these encodings. */
    if ((first & 0xff00u) == 0xee00u && (second & 0x0f10u) == 0x0f10u) {
        if (c->arch != ARM_ARCH_V7_CORTEX_A8 || (second >> 12) == 13u)
            return ARM_UNDEFINED;
        return exec_coprocessor(c, pc, ((uint32_t)first << 16) | second);
    }
    /* TBB/TBH T1 (A8.8.236). PC means this instruction +4, without
     * word alignment; the unsigned table entry counts halfwords from PC.
     * Complete the table read before publishing the branch destination. */
    if ((first & 0xfff0u) == 0xe8d0u && (second & 0xffe0u) == 0xf000u) {
        unsigned rn = first & 15u, rm = second & 15u;
        bool half = (second & 0x10u) != 0u;
        if (rn == 13u || rm == 13u || rm == 15u || (half && (c->cpsr & ARM_CPSR_E)))
            return ARM_UNDEFINED;
        uint32_t base = rn == 15u ? pc + 4u : c->r[rn];
        uint32_t address = base + (c->r[rm] << (half ? 1u : 0u));
        uint32_t entry = 0u;
        if (half && (address & 1u)) {
            arm_status_t status = a8_normal_memu(c, address, 2u, false, cpu_is_priv(c), &entry);
            if (status != ARM_OK) return status;
        } else entry = half ? mem_r16(c, address) : mem_r8(c, address);
        if (!c->abort_pending) *next = pc + 4u + 2u * entry;
        return ARM_OK;
    }
    /* LDRD/STRD immediate T1 and LDRD literal T1 (A8.8.72/73/210).
     * T32 names two independent data registers; only a load forbids equal
     * destinations. P=W=0 encodes exclusive/table-branch instructions. */
    if ((first & 0xfe40u) == 0xe840u && (first & 0x0120u)) {
        unsigned rn = first & 15u, rt = second >> 12, rt2 = (second >> 8) & 15u;
        bool pre = (first & 0x100u) != 0u, add = (first & 0x80u) != 0u;
        bool wb = (first & 0x20u) != 0u, load = (first & 0x10u) != 0u;
        if (rt == 13u || rt == 15u || rt2 == 13u || rt2 == 15u ||
            (load && rt == rt2) || (wb && (rn == rt || rn == rt2)) ||
            (rn == 15u && (!load || wb)))
            return ARM_UNDEFINED;
        /* SETEND BE is also refused: the shared data path is little-endian. */
        if (c->cpsr & ARM_CPSR_E) return ARM_UNDEFINED;
        uint32_t base = rn == 15u ? ((pc + 4u) & ~3u) : c->r[rn];
        uint32_t offset = (second & 0xffu) << 2;
        uint32_t adjusted = add ? base + offset : base - offset;
        if (!transfer_doubleword(c, pre ? adjusted : base, rt, rt2, !load)) return ARM_OK;
        if (wb) c->r[rn] = adjusted;
        return ARM_OK;
    }
    /* Thumb LDM/STM IA/DB, including PUSH/POP (DDI0406C.b A6.3.5).
     * Thumb forbids SP in a list, PC in a store, LR+PC in a load, single
     * register lists, and every writeback/base-list overlap. Once those
     * restrictions hold, the existing multiple-transfer semantics apply. */
    uint16_t multiple = first & 0xffc0u;
    if (multiple == 0xe880u || multiple == 0xe900u) {
        unsigned rn = first & 15u;
        bool load = (first & 0x10u) != 0u, wb = (first & 0x20u) != 0u;
        uint32_t list = second;
        if (rn == 15u || (list & (list - 1u)) == 0u || (list & 0x2000u) ||
            (!load && (list & 0x8000u)) || (load && (list & 0xc000u) == 0xc000u) ||
            (wb && (list & (1u << rn))))
            return ARM_UNDEFINED;
        uint32_t a32 = 0xe8000000u | (multiple == 0xe900u ? (1u << 24) : (1u << 23)) |
                       ((uint32_t)(first & 0x30u) << 16) | (rn << 16) | list;
        return exec_block_transfer(c, pc, a32, next);
    }
    /* Wide B/BL/BLX (DDI0406C.b A8.8.18/25). Both halfwords have already
     * been fetched, so a page fault cannot expose an intermediate LR. */
    if ((first & 0xf800u) == 0xf000u && (second & 0x8000u)) {
        uint32_t kind = second & 0xd000u;
        uint32_t sign = (first >> 10) & 1u;
        uint32_t j1 = (second >> 13) & 1u, j2 = (second >> 11) & 1u;
        uint32_t offset;
        if (kind == 0x8000u) {
            unsigned cond = (first >> 6) & 15u;
            /* Conditions 14/15 encode system operations, not branches. */
            if (cond >= 14u) return ARM_UNDEFINED;
            offset = (sign << 20) | (j2 << 19) | (j1 << 18) |
                     ((uint32_t)(first & 0x3fu) << 12) | ((second & 0x7ffu) << 1);
            if (sign) offset |= 0xffe00000u;
            if (arm_cond_passed(c, cond)) *next = pc + 4u + offset;
        } else {
            bool call = (kind & 0x4000u) != 0u;
            bool exchange = kind == 0xc000u;
            if (exchange && (second & 1u)) return ARM_UNDEFINED;
            uint32_t i1 = 1u ^ j1 ^ sign, i2 = 1u ^ j2 ^ sign;
            offset = (sign << 24) | (i1 << 23) | (i2 << 22) |
                     ((uint32_t)(first & 0x3ffu) << 12) | ((second & 0x7ffu) << 1);
            if (sign) offset |= 0xfe000000u;
            uint32_t base = pc + 4u;
            if (call) c->r[14] = base | 1u;
            if (exchange) {
                base &= ~3u;
                c->cpsr &= ~ARM_CPSR_T;
            }
            *next = base + offset;
        }
        return ARM_OK;
    }
    /* LDRT/BT/HT/SBT/SHT and STRT/BT/HT T1 (A8.8.71/83/87/91/92,
     * 209/219/220). These add imm8 without writeback and translate as User
     * while using the current register bank. Load Rn=PC is a literal alias. */
    uint16_t unpriv = first & 0xfff0u;
    if ((second & 0xf00u) == 0xe00u &&
        ((first & 0xfed0u) == 0xf810u || unpriv == 0xf850u ||
         unpriv == 0xf800u || unpriv == 0xf820u || unpriv == 0xf840u) &&
        (!(first & 0x10u) || (first & 15u) != 15u)) {
        unsigned rn = first & 15u, rt = second >> 12;
        bool load = (first & 0x10u) != 0u, sign = (first & 0x100u) != 0u;
        unsigned size = (first & 0x40u) ? 4u : (first & 0x20u) ? 2u : 1u;
        if (rn == 15u || rt == 13u || rt == 15u || (size > 1u && (c->cpsr & ARM_CPSR_E)))
            return ARM_UNDEFINED;
        uint32_t address = c->r[rn] + (second & 0xffu), value = c->r[rt];
        if (address & (size - 1u)) {
            arm_status_t status = a8_normal_memu(c, address, size, !load, false, &value);
            if (status != ARM_OK || c->abort_pending) return status;
        } else if (load) {
            value = size == 4u ? mem_r32_as(c, address, false) :
                    size == 2u ? mem_r16_as(c, address, false) : mem_r8_as(c, address, false);
        } else if (size == 4u) mem_w32_as(c, address, value, false);
        else if (size == 2u) mem_w16_as(c, address, (uint16_t)value, false);
        else mem_w8_as(c, address, (uint8_t)value, false);
        if (load && !c->abort_pending) {
            if (sign) value = size == 2u ? (uint32_t)(int32_t)(int16_t)value : (uint32_t)(int32_t)(int8_t)value;
            c->r[rt] = value;
        }
        return ARM_OK;
    }
    /* LDRB/H/SB/SH register T2 (A6.3.8/9). Rn=PC belongs to the literal
     * decoder below. Full-width LSL #0..3 offsets add without writeback. */
    if ((first & 0xfed0u) == 0xf810u && (first & 15u) != 15u &&
        (second & 0x0fc0u) == 0u) {
        unsigned rn = first & 15u, rt = second >> 12, rm = second & 15u;
        bool half = (first & 0x20u) != 0u, sign = (first & 0x100u) != 0u;
        /* LDRSH-to-PC and A8's non-MP PLDW allocation are unallocated
         * hints: NOP before interpreting Rm. PLD/PLI and Swift's PLDW
         * retain their specified Rm restrictions even though hints do no IO. */
        if (rt == 15u && half && (sign || c->arch == ARM_ARCH_V7_CORTEX_A8)) return ARM_OK;
        if (rt == 13u || rm == 13u || rm == 15u) return ARM_UNDEFINED;
        if (rt == 15u) return ARM_OK;
        uint32_t address = c->r[rn] + (c->r[rm] << ((second >> 4) & 3u));
        if (half && (address & 1u)) {
            uint32_t value = 0u;
            arm_status_t status = a8_normal_memu(c, address, 2u, false, cpu_is_priv(c), &value);
            if (status == ARM_OK && !c->abort_pending)
                c->r[rt] = sign ? (uint32_t)(int32_t)(int16_t)value : value;
            return status;
        }
        return thumb_load_small(c, address, rt, half, sign);
    }
    /* LDRB/H/SB/SH immediate and literal (A6.3.8/9). Rn=PC always
     * selects a literal before interpreting bits11:8 as indexing controls.
     * Unprivileged aliases were handled above. */
    if ((first & 0xfe50u) == 0xf810u) {
        unsigned rn = first & 15u, rt = second >> 12;
        bool literal = rn == 15u, imm12 = (first & 0x80u) != 0u;
        bool pre = true, add = imm12, wb = false;
        uint32_t offset = second & 0xfffu;
        if (!literal && !imm12) {
            if (!(second & 0x800u)) return ARM_UNDEFINED; /* register offset */
            pre = (second & 0x400u) != 0u;
            add = (second & 0x200u) != 0u;
            wb = (second & 0x100u) != 0u;
            if ((!pre && !wb) || (pre && add && !wb)) return ARM_UNDEFINED;
            offset = second & 0xffu;
        }
        /* These Rt=PC encodings are cache hints, never loads to PC. Our
         * memory model ignores PLD/PLDW/PLI; unallocated hints are NOPs.
         * In particular an unmapped hint address must not cause an abort. */
        if (rt == 15u && (literal || imm12 || (pre && !add && !wb))) return ARM_OK;
        if (rt == 13u || rt == 15u || (wb && rn == rt)) return ARM_UNDEFINED;
        uint32_t base = literal ? ((pc + 4u) & ~3u) : c->r[rn];
        uint32_t adjusted = add ? base + offset : base - offset;
        arm_status_t status = thumb_load_small(c, pre ? adjusted : base, rt,
                                               (first & 0x20u) != 0u, (first & 0x100u) != 0u);
        if (status == ARM_OK && wb && !c->abort_pending) c->r[rn] = adjusted;
        return status;
    }
    /* STRB/STRH immediate T2 (DDI0406C.b A8.8.206/216). Unlike STR,
     * these forms forbid SP as the source; SP remains a valid base. */
    if ((first & 0xffd0u) == 0xf880u) {
        unsigned rn = first & 15u, rt = second >> 12;
        if (rn == 15u || rt == 13u || rt == 15u) return ARM_UNDEFINED;
        uint32_t address = c->r[rn] + (second & 0xfffu);
        if (first & 0x20u) mem_w16(c, address, (uint16_t)c->r[rt]);
        else mem_w8(c, address, (uint8_t)c->r[rt]);
        return ARM_OK;
    }
    /* LDR/STR immediate T3 and LDR literal T2 (DDI0406C.b A8.8.62/64/203).
     * Ordinary imm12 offsets add to Rn; a literal uses Align(PC+4,4) and U.
     * No writeback. SP is permitted, and a PC load interworks. */
    if ((first & 0xffe0u) == 0xf8c0u || first == 0xf85fu) {
        unsigned rn = first & 15u, rt = second >> 12;
        bool load = (first & 0x10u) != 0u;
        if (!load && (rn == 15u || rt == 15u)) return ARM_UNDEFINED;
        uint32_t base = rn == 15u ? ((pc + 4u) & ~3u) : c->r[rn];
        uint32_t offset = second & 0xfffu;
        uint32_t address = (first & 0x80u) ? base + offset : base - offset;
        if (load) return thumb_load_word(c, address, rt, next);
        mem_w32(c, address, c->r[rt]);
        return ARM_OK;
    }
    /* STR/STRB/STRH register T2 (DDI0406C.b A8.8.205/208/218).
     * The complete offset register is shifted LSL #0..3. These forms add
     * without writeback, so otherwise legal operands may freely alias. */
    uint16_t indexed = first & 0xfff0u;
    if ((indexed == 0xf800u || indexed == 0xf820u || indexed == 0xf840u) &&
        (second & 0x0fc0u) == 0u) {
        unsigned rn = first & 15u, rt = second >> 12, rm = second & 15u;
        bool word = indexed == 0xf840u, half = indexed == 0xf820u;
        if (rn == 15u || rt == 15u || rm == 13u || rm == 15u || (!word && rt == 13u))
            return ARM_UNDEFINED;
        /* The shared data path is little-endian; byte stores are independent
         * of CPSR.E. Refuse unsupported multibyte order before any access. */
        if ((word || half) && (c->cpsr & ARM_CPSR_E)) return ARM_UNDEFINED;
        uint32_t address = c->r[rn] + (c->r[rm] << ((second >> 4) & 3u));
        if (word) mem_w32(c, address, c->r[rt]);
        else if (half) mem_w16(c, address, (uint16_t)c->r[rt]);
        else mem_w8(c, address, (uint8_t)c->r[rt]);
        return ARM_OK;
    }
    /* LDR register T2 (A8.8.65). Rn=PC was already decoded as a literal.
     * SP is a valid base/destination; PC destinations use checked interworking
     * and the dispatcher's final-IT-slot rule. No register writeback. */
    if (indexed == 0xf850u && (second & 0x0fc0u) == 0u) {
        unsigned rn = first & 15u, rt = second >> 12, rm = second & 15u;
        if (rm == 13u || rm == 15u || (c->cpsr & ARM_CPSR_E)) return ARM_UNDEFINED;
        uint32_t address = c->r[rn] + (c->r[rm] << ((second >> 4) & 3u));
        return thumb_load_word(c, address, rt, next);
    }
    /* Signed imm8, pre/post-indexed LDR/STR and STRB/STRH, including
     * single-register PUSH/POP aliases. P=U=1,W=0 belongs to the separate
     * unprivileged family, and P=W=0 is unallocated. Validate before access. */
    if ((indexed == 0xf800u || indexed == 0xf820u ||
         indexed == 0xf840u || indexed == 0xf850u) && (second & 0x800u)) {
        unsigned rn = first & 15u, rt = second >> 12;
        bool load = indexed == 0xf850u, word = (first & 0x40u) != 0u;
        bool pre = (second & 0x400u) != 0u, add = (second & 0x200u) != 0u;
        bool wb = (second & 0x100u) != 0u;
        if (rn == 15u || (!pre && !wb) || (pre && add && !wb) ||
            (wb && rn == rt) || (!load && (rt == 15u || (!word && rt == 13u))))
            return ARM_UNDEFINED;
        uint32_t offset = second & 0xffu;
        uint32_t adjusted = add ? c->r[rn] + offset : c->r[rn] - offset;
        uint32_t address = pre ? adjusted : c->r[rn];
        if (load) {
            arm_status_t status = thumb_load_word(c, address, rt, next);
            if (status != ARM_OK) return status;
        } else if (word) mem_w32(c, address, c->r[rt]);
        else if (first & 0x20u) mem_w16(c, address, (uint16_t)c->r[rt]);
        else mem_w8(c, address, (uint8_t)c->r[rt]);
        if (wb && !c->abort_pending) c->r[rn] = adjusted;
        return ARM_OK;
    }
    /* PKHBT/PKHTB T1 (A8.8.125) occupy a separate shifted-register
     * opcode. S and T must be zero; Thumb also forbids every SP operand.
     * Reuse A32 packing, including its encoded-zero ASR32 semantics. */
    if ((first & 0xffe0u) == 0xeac0u && !(second & 0x8000u)) {
        unsigned rn = first & 15u, rd = (second >> 8) & 15u, rm = second & 15u;
        unsigned amount = ((second >> 10) & 0x1cu) | ((second >> 6) & 3u);
        if ((first & 0x10u) || (second & 0x10u) || rn == 13u || rn == 15u ||
            rd == 13u || rd == 15u || rm == 13u || rm == 15u)
            return ARM_UNDEFINED;
        return exec_media(c, pc, 0xe6800010u | (rn << 16) | (rd << 12) |
                          (amount << 7) | ((second & 0x20u) << 1) | rm);
    }
    /* Modified-immediate and shifted-register data processing share their
     * operations (A6.3.1/2/11). Logical flags use the expansion/shifter carry;
     * arithmetic uses the original C input and its own carry/overflow output.
     * Validate MOV/MVN and flag-only aliases before touching registers/flags. */
    bool shifted = (first & 0xfe00u) == 0xea00u;
    if ((shifted || (first & 0xfa00u) == 0xf000u) && !(second & 0x8000u)) {
        unsigned op = (first >> 5) & 15u, rn = first & 15u;
        unsigned rd = (second >> 8) & 15u;
        unsigned rm = second & 15u, type = (second >> 4) & 3u;
        unsigned amount = ((second >> 10) & 0x1cu) | ((second >> 6) & 3u);
        bool set = (first & 0x10u) != 0u;
        bool move = (op == 2u || op == 3u) && rn == 15u;
        /* MOV.W without S permits SP in exactly one operand, unlike its
         * shifted and MVN aliases (A8.8.103). PC remains forbidden. */
        bool sp_move = shifted && op == 2u && move && !set && type == 0u && amount == 0u;
        if (shifted && (rm == 15u || (rm == 13u && (!sp_move || rd == 13u))))
            return ARM_UNDEFINED;
        if (op <= 4u) {
            bool test = (op == 0u || op == 4u) && rd == 15u && set; /* TST/TEQ */
            if ((rd == 13u && !sp_move) || (rd == 15u && !test) || (!move && (rn == 13u || rn == 15u)))
                return ARM_UNDEFINED;
        } else if (op == 8u || op == 13u) {
            /* ADD/SUB allow SP as a source, and as destination only in
             * that form. Rd=PC,S=1 means CMN/CMP, never a PC write. */
            if (rn == 15u || (rd == 13u && rn != 13u) || (rd == 15u && !set))
                return ARM_UNDEFINED;
            if (shifted && rd == 13u && (type != 0u || amount > 3u))
                return ARM_UNDEFINED; /* SP update allows only LSL #0..3. */
        } else if (op == 10u || op == 11u || op == 14u) {
            if (rn == 13u || rn == 15u || rd == 13u || rd == 15u)
                return ARM_UNDEFINED;
        } else {
            return ARM_UNDEFINED;
        }
        uint32_t imm12 = ((uint32_t)(first & 0x400u) << 1) |
                         ((second & 0x7000u) >> 4) | (second & 0xffu);
        uint32_t value = imm12 & 0xffu;
        bool carry = (c->cpsr & ARM_CPSR_C) != 0;
        if (shifted) {
            value = barrel_shift(c->r[rm], type, amount, false, &carry);
        } else if (imm12 < 0x400u) {
            unsigned pattern = imm12 >> 8;
            if (pattern && !value) return ARM_UNDEFINED;
            if (pattern == 1u) value |= value << 16;
            else if (pattern == 2u) value = (value << 24) | (value << 8);
            else if (pattern == 3u) value *= 0x01010101u;
        } else {
            uint32_t unrotated = 0x80u | (imm12 & 0x7fu);
            unsigned shift = imm12 >> 7; /* always 8..31 */
            value = ror32(unrotated, shift);
            carry = (value >> 31) != 0;
        }
        uint32_t result;
        uint32_t source = move ? 0u : c->r[rn];
        switch (op) {
        case 0u:  result = source & value; break;
        case 1u:  result = source & ~value; break;
        case 2u:  result = source | value; break;
        case 3u:  result = source | ~value; break;
        case 4u:  result = source ^ value; break;
        case 8u:  result = alu_add(c, c->r[rn], value, 0u, set); break;
        case 10u: result = alu_add(c, c->r[rn], value, get_flag(c, ARM_CPSR_C), set); break;
        case 11u: result = alu_sub(c, c->r[rn], value, get_flag(c, ARM_CPSR_C), set); break;
        case 13u: result = alu_sub(c, c->r[rn], value, 1u, set); break;
        case 14u: result = alu_sub(c, value, c->r[rn], 1u, set); break;
        default: return ARM_UNDEFINED;
        }
        if (op <= 4u) alu_logic_flags(c, result, carry, set);
        if (rd != 15u) c->r[rd] = result;
        return ARM_OK;
    }
    /* MUL/MLA/MLS (A8.8.100/101/114). Thumb wide multiply never sets
     * flags. Read all sources before writing an overlapping destination. */
    if ((first & 0xfff0u) == 0xfb00u && !(second & 0xe0u)) {
        unsigned rn = first & 15u, rm = second & 15u;
        unsigned rd = (second >> 8) & 15u, ra = second >> 12;
        bool subtract = (second & 0x10u) != 0u;
        if (rn == 13u || rn == 15u || rm == 13u || rm == 15u ||
            rd == 13u || rd == 15u || ra == 13u || (subtract && ra == 15u))
            return ARM_UNDEFINED;
        uint32_t product = c->r[rn] * c->r[rm];
        uint32_t addend = ra == 15u ? 0u : c->r[ra]; /* Ra=PC is MUL. */
        c->r[rd] = subtract ? addend - product : addend + product;
        return ARM_OK;
    }
    /* SMMUL/SMMLA/SMMLS and their rounded forms (A8.8.184..186).
     * Ra=PC denotes no accumulator only in the add encoding. Thumb's SP/PC
     * restrictions precede every operand read; no flags, including Q, change. */
    if (((first & 0xfff0u) == 0xfb50u || (first & 0xfff0u) == 0xfb60u) &&
        !(second & 0xe0u)) {
        unsigned rn = first & 15u, rm = second & 15u;
        unsigned rd = (second >> 8) & 15u, ra = second >> 12;
        bool subtract = (first & 0xfff0u) == 0xfb60u;
        if (rn == 13u || rn == 15u || rm == 13u || rm == 15u ||
            rd == 13u || rd == 15u || ra == 13u || (subtract && ra == 15u))
            return ARM_UNDEFINED;
        c->r[rd] = signed_highword(c->r[rn], c->r[rm], ra == 15u ? 0u : c->r[ra],
                                  subtract, (second & 0x10u) != 0u);
        return ARM_OK;
    }
    /* SMULL/UMULL/SMLAL/UMLAL and UMAAL (A8.8.178/189/255..257).
     * Standard long forms share A32 arithmetic after Thumb's stricter
     * register checks. UMAAL adds two unsigned words, not a 64-bit pair. */
    if ((first & 0xff90u) == 0xfb80u &&
        (!(second & 0xf0u) || ((first & 0xfff0u) == 0xfbe0u && (second & 0xf0u) == 0x60u))) {
        unsigned rn = first & 15u, rm = second & 15u;
        unsigned lo = second >> 12, hi = (second >> 8) & 15u;
        if (rn == 13u || rn == 15u || rm == 13u || rm == 15u ||
            lo == 13u || lo == 15u || hi == 13u || hi == 15u || lo == hi)
            return ARM_UNDEFINED;
        if (second & 0x60u) {
            uint64_t result = (uint64_t)c->r[rn] * c->r[rm] + c->r[lo] + c->r[hi];
            c->r[lo] = (uint32_t)result;
            c->r[hi] = (uint32_t)(result >> 32);
            return ARM_OK;
        }
        uint32_t a32 = 0xe0800090u | ((first & 0x20u) ? 0u : (1u << 22)) |
                       ((first & 0x40u) ? (1u << 21) : 0u) |
                       (hi << 16) | (lo << 12) | (rm << 8) | rn;
        return exec_multiply_long(c, pc, a32);
    }
    /* SBFX/UBFX and BFI/BFC (A8.8.19/20/164/246). The low field is
     * width-1 for extraction, but the inclusive top bit for insertion.
     * Check ranges before shifts, including the valid full-width case. */
    uint16_t field_operation = first & 0xfff0u;
    if ((field_operation == 0xf340u || field_operation == 0xf3c0u || field_operation == 0xf360u) &&
        !(second & 0x8020u)) {
        unsigned rn = first & 15u, rd = (second >> 8) & 15u;
        unsigned lsb = ((second >> 10) & 0x1cu) | ((second >> 6) & 3u);
        unsigned limit = second & 31u;
        bool insert = field_operation == 0xf360u;
        if (rd == 13u || rd == 15u || rn == 13u || (!insert && rn == 15u))
            return ARM_UNDEFINED;
        return exec_bitfield(c, rd, rn, lsb, limit, insert, field_operation == 0xf340u);
    }
    uint16_t operation = first & 0xfbf0u;
    /* ADDW/SUBW T4, SP aliases and ADR T2/T3 (DDI0406C.b A8.8.4/9/12/
     * 221/225). The plain imm12 is not a modified/rotated immediate. Only
     * SP arithmetic permits Rd=SP; no form permits Rd=PC or changes flags.
     * ADR uses the aligned architectural Thumb PC, even across address wrap. */
    if ((operation == 0xf200u || operation == 0xf2a0u) && !(second & 0x8000u)) {
        unsigned rn = first & 15u, rd = (second >> 8) & 15u;
        if (rd == 15u || (rd == 13u && rn != 13u)) return ARM_UNDEFINED;
        uint32_t immediate = ((uint32_t)(first & 0x400u) << 1) |
                             ((second & 0x7000u) >> 4) | (second & 0xffu);
        uint32_t source = rn == 15u ? ((pc + 4u) & ~3u) : c->r[rn];
        c->r[rd] = operation == 0xf2a0u ? source - immediate : source + immediate;
        return ARM_OK;
    }
    /* MOVW T3 / MOVT T1: imm4:i:imm3:imm8, no flag changes. ARMv7 forbids
     * SP and PC here (DDI0406C.b A8.8.102/106). Check before any register write. */
    if ((operation == 0xf240u || operation == 0xf2c0u) && !(second & 0x8000u)) {
        unsigned rd = (second >> 8) & 15u;
        if (rd == 13u || rd == 15u) return ARM_UNDEFINED;
        uint32_t immediate = ((uint32_t)(first & 15u) << 12) |
                             ((uint32_t)(first & 0x400u) << 1) |
                             ((second & 0x7000u) >> 4) | (second & 0xffu);
        c->r[rd] = operation == 0xf2c0u ?
                   (c->r[rd] & 0xffffu) | (immediate << 16) : immediate;
        return ARM_OK;
    }
    /* LSL/LSR/ASR/ROR register T2 (A8.8.17/95/97/150). Unlike an
     * immediate shift, zero means no shift for every operation. Only Rm's
     * low byte is used; read both operands before writing an alias. */
    if ((first & 0xff80u) == 0xfa00u && (second & 0xf0f0u) == 0xf000u) {
        unsigned rn = first & 15u, rd = (second >> 8) & 15u, rm = second & 15u;
        if (rn == 13u || rn == 15u || rd == 13u || rd == 15u || rm == 13u || rm == 15u)
            return ARM_UNDEFINED;
        bool carry = (c->cpsr & ARM_CPSR_C) != 0u;
        uint32_t value = barrel_shift(c->r[rn], (first >> 5) & 3u, c->r[rm] & 255u, true, &carry);
        c->r[rd] = value;
        alu_logic_flags(c, value, carry, (first & 0x10u) != 0u);
        return ARM_OK;
    }
    /* CLZ/RBIT T1 and REV/REV16/REVSH T2 (A8.8.33/144..147). Rm is
     * encoded twice; inconsistent copies and SP/PC are unpredictable.
     * All five operations preserve flags and read before writing an alias. */
    bool count_zeroes = (first & 0xfff0u) == 0xfab0u && (second & 0xf0f0u) == 0xf080u;
    bool reversal = (first & 0xfff0u) == 0xfa90u && (second & 0xf0c0u) == 0xf080u;
    if (count_zeroes || reversal) {
        unsigned rm = first & 15u, rd = (second >> 8) & 15u;
        if (rm != (second & 15u) || rm == 13u || rm == 15u || rd == 13u || rd == 15u)
            return ARM_UNDEFINED;
        uint32_t value = c->r[rm], result = 0u;
        if (count_zeroes) {
            if (!value) result = 32u;
            else while (!(value & 0x80000000u)) { value <<= 1; result++; }
        } else if ((second & 0x30u) == 0x20u) { /* RBIT */
            for (unsigned bit = 0; bit < 32u; bit++) {
                result = (result << 1) | (value & 1u);
                value >>= 1;
            }
        } else if (!(second & 0x30u)) { /* REV */
            result = ((value & 0xffu) << 24) | ((value & 0xff00u) << 8) |
                     ((value >> 8) & 0xff00u) | (value >> 24);
        } else if ((second & 0x30u) == 0x10u) { /* REV16 */
            result = ((value & 0x00ff00ffu) << 8) | ((value >> 8) & 0x00ff00ffu);
        } else { /* REVSH */
            result = sign_extend16(((value & 0xffu) << 8) | ((value >> 8) & 0xffu));
        }
        c->r[rd] = result;
        return ARM_OK;
    }
    /* Thumb extend/extend-and-add (A8.8.230..235/271..276). The A32
     * operation has identical rotation, extension and lane arithmetic,
     * but Thumb additionally forbids SP in every operand position. */
    if ((first & 0xff80u) == 0xfa00u && (second & 0xf0c0u) == 0xf080u) {
        static const unsigned a32_ops[] = {0xbu,0xfu,0x8u,0xcu,0xau,0xeu};
        unsigned op = (first >> 4) & 7u, rn = first & 15u;
        unsigned rd = (second >> 8) & 15u, rm = second & 15u;
        unsigned rotate = (second >> 4) & 3u;
        if (op >= 6u || rn == 13u || rd == 13u || rd == 15u || rm == 13u || rm == 15u)
            return ARM_UNDEFINED;
        return exec_media(c, pc, 0xe6800070u | (a32_ops[op] << 20) |
                          (rn << 16) | (rd << 12) | (rotate << 10) | rm);
    }
    /* Never reinterpret an unknown wide instruction as legacy BL halves. */
    return ARM_UNDEFINED;
}

/* A positive A32 boundary keeps this partial ARMv4T profile out of every
 * later extension, including miscellaneous instructions otherwise accepted
 * by the ARM1176 decoder. This deliberately excludes valid but unaudited
 * ARMv4T families as well. Expand with architectural and execution tests. */
static bool v4t_a32_supported(const arm_cpu_t *c, uint32_t insn) {
    unsigned group = (insn >> 25) & 7u;
    if (group == 5u) return true;                        /* B / BL */
    if (group == 4u) {                                  /* LDM / STM */
        if ((insn & 0x00508000u) == 0x00508000u &&
            (c->spsr[arm_bank_of_mode(c->cpsr)] & 0x0fffff00u))
            return false;
        return true;
    }
    if (group == 2u || (group == 3u && !(insn & 0x10u))) return true;
    if (group > 1u) return false;
    if ((insn & 0x0ffffff0u) == 0x012fff10u) return true; /* BX */
    if ((insn & 0x0fbf0fffu) == 0x010f0000u)             /* MRS */
        return ((insn >> 12) & 15u) != 15u;
    if ((insn & 0x0fb0fff0u) == 0x0120f000u)             /* MSR reg */
        return (insn & 15u) != 15u && (insn & 0x000f0000u) != 0u;
    if ((insn & 0x0fb0f000u) == 0x0320f000u)             /* MSR imm */
        return (insn & 0x000f0000u) != 0u;
    if ((insn & 0x0fc000f0u) == 0x00000090u) {          /* MUL / MLA */
        unsigned d=(insn>>16)&15u, a=(insn>>12)&15u;
        unsigned s=(insn>>8)&15u, m=insn&15u;
        /* ARMv4 forbids PC operands and destination == first source.
         * MUL's unused addend field must have its defined zero encoding. */
        return d!=15u && s!=15u && m!=15u && d!=m &&
            ((insn&0x00200000u) ? a!=15u : a==0u);
    }
    if ((insn & 0x0f8000f0u) == 0x00800090u) {          /* long multiply */
        unsigned hi=(insn>>16)&15u, lo=(insn>>12)&15u;
        unsigned s=(insn>>8)&15u, m=insn&15u;
        /* Retain the conservative pre-v6 first-source overlap boundary.
         * DDI0100I relaxes it for known implementations; this partial
         * generic profile does not identify one of those implementations. */
        return hi!=15u && lo!=15u && s!=15u && m!=15u &&
            hi!=lo && hi!=m && lo!=m;
    }
    if (group == 0u && (insn & 0x90u) == 0x90u) {
        unsigned sh=(insn>>5)&3u;
        /* ARMv4 halfword stores and unsigned/signed loads only. L=0,S=1
         * encodings became doubleword transfers in v5TE and remain refused. */
        return sh==1u || (sh!=0u && (insn&0x00100000u));
    }
    unsigned opcode = (insn >> 21) & 15u, rd = (insn >> 12) & 15u;
    if (opcode >= 8u && opcode <= 11u)                  /* TST..CMN */
        return (insn & 0x00100000u) != 0u && rd == 0u;
    if (rd == 15u && (insn & 0x00100000u) &&
        (c->spsr[arm_bank_of_mode(c->cpsr)] & 0x0fffff00u))
        return false;
    return true;                                       /* ordinary ALU */
}

arm_status_t arm_step(arm_cpu_t *c) {
    if (!arm_arch_is_valid(c->arch)) return ARM_UNDEFINED;
    if (arm_bus_access_failed(c->bus)) return ARM_HALT;
    uint32_t pc   = c->r[15];

    /* A corrupted snapshot or malformed exception frame must not turn an
     * unimplemented CPSR mode into privileged User-bank execution. */
    if (!arm_mode_is_valid(c->cpsr)) return ARM_UNDEFINED;
    /* No ARMv6 status bits, CP15 translation or alignment configuration may
     * be injected into this core through host state. */
    if (c->arch == ARM_ARCH_V4T &&
        ((c->cpsr & 0x0fffff00u) || c->cp15.sctlr != 0u))
        return ARM_UNDEFINED;

    /* Sample the interrupt lines before fetching. FIQ outranks IRQ. The return
     * address convention is "next instruction + 4", so handlers return with
     * SUBS pc, lr, #4. */
    if (c->fiq_line && !(c->cpsr & ARM_CPSR_F)) {
        uint32_t vec;
        c->cycles++;
        take_exception(c, ARM_VEC_FIQ, ARM_MODE_FIQ, pc + 4, true, &vec);
        c->r[15] = vec;
        return ARM_OK;
    }
    if (c->irq_line && !(c->cpsr & ARM_CPSR_I)) {
        uint32_t vec;
        c->cycles++;
        take_exception(c, ARM_VEC_IRQ, ARM_MODE_IRQ, pc + 4, false, &vec);
        c->r[15] = vec;
        return ARM_OK;
    }

    /* Thumb execution is a separate missing capability. IRQ/FIQ entry above
     * may still leave Thumb state architecturally before this boundary. */
    if (c->arch == ARM_ARCH_V4T && ((c->cpsr & ARM_CPSR_T) || (pc & 3u)))
        return ARM_UNDEFINED;

    /* Instruction fetch is translated too; a fault here is a prefetch abort.
     * ARM_ACCESS_FETCH rather than "a read": it is what lets the walker check
     * XN, so branching into a data page dies here with IFAR pointing at the
     * branch target instead of executing whatever the data happened to be. */
    uint32_t fetch_pa = 0u;
    /*
     * The fetch-block fast path. See the fetch_* fields in arm.h for why this
     * exists; in short, every instruction pays a translate and an indirect bus
     * call, and inside a 1 KB block both answer the same thing up to 1024
     * times running.
     *
     * A hit requires the same block, the same flush generation and the same
     * privilege -- the three things that can change what a fetch resolves to
     * or whether it is permitted. On a miss the ORIGINAL path runs unchanged,
     * fault behaviour included, and the cache is refilled only if the block is
     * plain RAM.
     */
    const bool fetch_priv = cpu_is_priv(c);
    const uint32_t fetch_blk = pc & ~0x3ffu;
    const uint8_t *fetch_host = NULL;

    if (c->fetch_host && c->fetch_blk == fetch_blk &&
        c->fetch_gen == c->tlb_gen && c->fetch_priv == fetch_priv) {
        fetch_host = c->fetch_host + (pc - fetch_blk);
    } else {
        uint32_t fetch_fsr = arm_mmu_translate(c, pc, ARM_ACCESS_FETCH,
                                               fetch_priv, &fetch_pa);
        if (fetch_fsr) {
            uint32_t vec;
            if (fetch_fsr == ARM_MMU_BUS_FAILURE) return ARM_HALT;
            c->cycles++;
            c->cp15.ifsr = fetch_fsr;
            c->cp15.ifar = pc;
            take_exception(c, ARM_VEC_PREFETCH, ARM_MODE_ABT, pc + 4, false,
                           &vec);
            c->r[15] = vec;
            return ARM_OK;
        }
        if (c->bus->host_ram) {
            uint8_t *blk = c->bus->host_ram(c->bus->ctx, fetch_pa & ~0x3ffu,
                                            0x400u);
            if (blk) {
                c->fetch_host = blk;
                c->fetch_blk  = fetch_blk;
                c->fetch_gen  = c->tlb_gen;
                c->fetch_priv = fetch_priv;
                fetch_host    = blk + (pc - fetch_blk);
            }
        }
    }
    /* Dispatch Thumb before ARM. ARMv7 wide instructions fetch both
     * halfwords and retire once; ARM1176 retains its legacy framing. */
    if (c->cpsr & ARM_CPSR_T) {
        /* Assembled from bytes rather than memcpy'd, so it does not depend on
         * the host's endianness; the bus contract is little-endian either
         * way. Instructions are aligned, so a fetch never leaves the block. */
        uint16_t tinsn = fetch_host
            ? (uint16_t)((uint16_t)fetch_host[0] |
                         ((uint16_t)fetch_host[1] << 8))
            : c->bus->read16(c->bus->ctx, fetch_pa);
        if (arm_bus_access_failed(c->bus)) return ARM_HALT;
        uint32_t tnext = pc + 2;
        c->cycles++;
        arm_status_t tst = ARM_OK;
        bool exception_taken = false;
        bool v7 = arm_arch_uses_thumb2_encoding(c->arch);
        unsigned it = v7 ? thumb_it_state(c) : 0u;
        uint32_t prefix = tinsn & 0xf800u;
        bool wide = v7 && (prefix == 0xe800u || prefix == 0xf000u || prefix == 0xf800u);
        uint16_t second = 0;
        if (wide) {
            /* The second halfword can be on a different virtual page, with
             * different physical backing or permissions. Finish both fetches
             * before decode so a fault cannot leave a partial register write. */
            uint32_t second_pa;
            uint32_t second_fsr = arm_mmu_translate(c, pc + 2u, ARM_ACCESS_FETCH,
                                                   fetch_priv, &second_pa);
            if (second_fsr) {
                uint32_t vec;
                if (second_fsr == ARM_MMU_BUS_FAILURE) return halt_failed_instruction(c);
                c->cp15.ifsr = second_fsr;
                c->cp15.ifar = pc + 2u;
                take_exception(c, ARM_VEC_PREFETCH, ARM_MODE_ABT, pc + 4u,
                               false, &vec);
                c->r[15] = vec;
                return ARM_OK;
            }
            second = c->bus->read16(c->bus->ctx, second_pa);
            if (arm_bus_access_failed(c->bus)) return halt_failed_instruction(c);
            tnext = pc + 4u;
        }
        if (!thumb_it_placement(it, tinsn, second, wide)) return ARM_UNDEFINED;
        /* A failed condition suppresses data effects, never instruction
         * fetches. Consistently skip undefined encodings in this case as
         * permitted for ARMv7-A (DDI0406C.b B1.9.2). BKPT is unconditional. */
        if (!it || arm_cond_passed(c, it >> 4) || (!wide && (tinsn & 0xff00u) == 0xbe00u)) {
            if (wide) tst = thumb32_step(c, pc, tinsn, second, &tnext);
            else tst = thumb_step(c, pc, tinsn, &tnext, &exception_taken);
        }
        if (tst == ARM_HALT) return ARM_HALT;
        if (c->abort_pending) return take_pending_data_abort(c, pc);
        if (arm_bus_access_failed(c->bus)) return halt_failed_instruction(c);
        if (tst == ARM_GUEST_UNDEFINED) return take_undefined_instruction(c, pc);
        if (tst == ARM_OK) {
            if (it && !exception_taken) thumb_advance_it(c, it);
            c->r[15] = tnext;
        }
        return tst;
    }

    uint32_t insn = fetch_host
        ? ((uint32_t)fetch_host[0] | ((uint32_t)fetch_host[1] << 8) |
           ((uint32_t)fetch_host[2] << 16) | ((uint32_t)fetch_host[3] << 24))
        : c->bus->read32(c->bus->ctx, fetch_pa);
    uint32_t next = pc + 4;
    arm_status_t st = ARM_OK;

    c->cycles++;

    uint32_t cond = insn >> 28;
    if (arm_bus_access_failed(c->bus)) return halt_failed_instruction(c);

    /* cond==0xF is NOT "always" on ARMv6 — it is the unconditional instruction
     * space (PLD, BLX immediate, SETEND, CPS, RFE, SRS). Decoding it as a
     * normal conditional instruction is catastrophic: PLD would fall into the
     * single-data-transfer decode as "LDRB pc,[Rn]" and branch to whatever byte
     * it loaded. ARMv6-optimised code (memcpy loops in libSystem, XNU copy
     * routines) issues PLD constantly. */
    if (cond == 0xfu) {
        if (c->arch == ARM_ARCH_V4T) { c->cycles--; return ARM_UNDEFINED; }
        /* PLD is a hint; a no-op is architecturally correct. Both the immediate
         * and register forms have bits[27:26]==01 and the Rd field SBO (1111). */
        /*
         * CLREX must be tested BEFORE PLD. Its encoding 0xF57FF01F satisfies
         * the PLD pattern (bits[27:26]==01 with the Rd field all ones), so
         * with PLD first it is silently treated as a hint and does nothing —
         * which looks harmless and is not: a STREX the architecture requires
         * to fail then succeeds, and two threads can both hold one lock.
         */
        if (insn == 0xf57ff01fu) {
            c->excl_valid = false;
            c->r[15] = next;
            return ARM_OK;
        }
        /* A32 DSB/DMB/ISB also match the broad hint mask below, but belong
         * only to ARMv7. Decode them explicitly so ARM1176 cannot inherit
         * these instructions. DDI0406C.b A8.8.43/44/53 requires unsupported
         * and reserved option values to execute as full-system barriers.
         *
         * This single-CPU interpreter completes each bus access and CP15
         * change synchronously. It has no pending write buffer or prefetched
         * instructions: fetch_host caches an address, and each step reads
         * the current bytes. Thus the full-system ordering/completion and
         * instruction-refetch requirements need no additional queued work. */
        uint32_t barrier = insn & 0xfffffff0u;
        if (barrier == 0xf57ff040u || barrier == 0xf57ff050u ||
            barrier == 0xf57ff060u) {
            if (!arm_arch_has_a32_barriers(c->arch)) return ARM_UNDEFINED;
            c->r[15] = next;
            return ARM_OK;
        }
        if (a8_neon_bitwise_space(c, insn) || a8_neon_immediate_space(c, insn) ||
            a8_neon_multiply_space(c, insn) || a8_neon_add_space(c, insn) ||
            a8_neon_int_addsub_space(c, insn) || a8_neon_shift_imm_space(c, insn) ||
            a8_neon_extract_space(c, insn) || a8_neon_reverse_space(c, insn) || a8_neon_sign_space(c, insn) || a8_neon_transpose_space(c, insn) ||
            a8_neon_zip_space(c, insn) || a8_neon_macc_space(c, insn) || a8_neon_by_scalar_space(c, insn) || a8_neon_integer_space(c, insn) ||
            a8_neon_minmax_space(c, insn) || a8_neon_compare_ge_space(c, insn) || a8_neon_compare_zero_space(c, insn) ||
            a8_neon_recip_estimate_space(c, insn) || a8_neon_recip_step_space(c, insn)) {
            arm_status_t status = a8_neon_bitwise_space(c, insn) ? exec_a8_neon_bitwise(c, insn) :
                a8_neon_immediate_space(c, insn) ? exec_a8_neon_immediate(c, insn) :
                a8_neon_multiply_space(c, insn) ? exec_a8_neon_multiply(c, insn) :
                a8_neon_add_space(c, insn) ? exec_a8_neon_add(c, insn) :
                a8_neon_int_addsub_space(c, insn) ? exec_a8_neon_int_addsub(c, insn) :
                a8_neon_shift_imm_space(c, insn) ? exec_a8_neon_shift_imm(c, insn) :
                a8_neon_extract_space(c, insn) ? exec_a8_neon_extract(c, insn) :
                a8_neon_reverse_space(c, insn) ? exec_a8_neon_reverse(c, insn) :
                a8_neon_sign_space(c, insn) ? exec_a8_neon_sign(c, insn) :
                a8_neon_transpose_space(c, insn) ? exec_a8_neon_transpose(c, insn) :
                a8_neon_zip_space(c, insn) ? exec_a8_neon_zip(c, insn) :
                a8_neon_by_scalar_space(c, insn) ? exec_a8_neon_by_scalar(c, insn) :
                a8_neon_integer_space(c, insn) ? exec_a8_neon_integer(c, insn) :
                a8_neon_minmax_space(c, insn) ? exec_a8_neon_minmax(c, insn) :
                a8_neon_compare_ge_space(c, insn) ? exec_a8_neon_compare_ge(c, insn) :
                a8_neon_compare_zero_space(c, insn) ? exec_a8_neon_compare_zero(c, insn) :
                a8_neon_recip_estimate_space(c, insn) ? exec_a8_neon_reciprocal(c, insn, false) :
                a8_neon_recip_step_space(c, insn) ? exec_a8_neon_reciprocal(c, insn, true) : exec_a8_neon_macc(c, insn);
            if (status == ARM_GUEST_UNDEFINED) return take_undefined_instruction(c, pc);
            if (status != ARM_OK) return status;
            c->r[15] = next;
            return ARM_OK;
        }
        /* D15/D31 occupy the same field as the broad hint decoder's Rd=PC.
         * Decode A8 structure memory first; unsupported NEON forms must not
         * silently become preload hints. Actual PLD/PLI have bit20 set. */
        if (c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0xff100000u) == 0xf4000000u) {
            if (!a8_neon_single_elements_space(c, insn) && !a8_neon_pairs_space(c, insn) &&
                !a8_neon_lane_space(c, insn) && !a8_neon_replicate_space(c, insn))
                return ARM_UNDEFINED;
            arm_status_t status = a8_neon_replicate_space(c, insn) ? exec_a8_neon_replicate(c, insn) :
                a8_neon_pairs_space(c, insn) ? exec_a8_neon_pairs(c, insn) :
                a8_neon_lane_space(c, insn) ? exec_a8_neon_lane(c, insn) : exec_a8_neon_single_elements(c, insn);
            if (c->abort_pending) return take_pending_data_abort(c, pc);
            if (arm_bus_access_failed(c->bus)) return halt_failed_instruction(c);
            if (status == ARM_GUEST_UNDEFINED) return take_undefined_instruction(c, pc);
            if (status != ARM_OK) return status;
            c->r[15] = next;
            return ARM_OK;
        }
        if ((insn & 0x0c00f000u) == 0x0400f000u) {
            c->r[15] = next;
            return ARM_OK;
        }
        /*
         * CPS — change processor state. Kernels use this constantly to mask
         * interrupts and switch mode in one instruction; real XNU reaches it
         * within the first 40k instructions.
         *   1111 0001 0000 imod M 0 0000 000 A I F 0 mode
         * imod 10 = enable (clear the mask bits), 11 = disable (set them);
         * M selects whether the mode field is applied.
         */
        if ((insn & 0xfff1fe20u) == 0xf1000000u) {
            /*
             * "CPS is a no-op if executed in User mode" (ARM ARM A4.1.16).
             * Unprivileged code can neither unmask an interrupt nor change
             * mode. Executing it regardless is a privilege escalation: a user
             * program running "CPS #0x13" would continue in SVC with its own
             * registers and its own PC, and "CPSIE i" would let it run with
             * interrupts it is not allowed to touch. The kernel-only boot can
             * never expose this — XNU only ever reaches CPS from a privileged
             * mode — so it stays invisible until launchd and dyld run.
             */
            if (!cpu_is_priv(c)) { c->r[15] = next; return ARM_OK; }
            unsigned imod = (insn >> 18) & 3u;
            bool     chg_mode = (insn >> 17) & 1u;
            if (chg_mode && !arm_mode_is_valid(insn)) return ARM_UNDEFINED;
            if (imod & 2u) {
                bool disable = (imod & 1u) != 0;
                if (insn & ARM_CPSR_A) set_flag(c, ARM_CPSR_A, disable);
                if (insn & ARM_CPSR_I) set_flag(c, ARM_CPSR_I, disable);
                if (insn & ARM_CPSR_F) set_flag(c, ARM_CPSR_F, disable);
            }
            if (chg_mode) arm_set_mode(c, insn & ARM_CPSR_MODE_MASK);
            c->r[15] = next;
            return ARM_OK;
        }

        /* BLX <immediate>: an unconditional call that always switches to Thumb.
         *   1111 101 H imm24    target = PC + 8 + (imm24 << 2) + (H << 1) */
        if ((insn & 0xfe000000u) == 0xfa000000u) {
            int32_t off = (int32_t)(insn << 8) >> 6;      /* sign-extend, <<2 */
            uint32_t h = (insn >> 24) & 1u;
            c->r[14] = pc + 4;
            c->cpsr |= ARM_CPSR_T;
            c->r[15] = (pc + 8 + (uint32_t)off + (h << 1)) & ~1u;
            return ARM_OK;
        }

        /*
         * SRS — Store Return State. Pushes the current mode's LR and SPSR onto
         * the banked stack of the mode named in the instruction. XNU uses it on
         * exception entry, paired with RFE to return.
         *   1111 100 P U 1 W 0 1101 0000 0101 000 mode
         */
        if ((insn & 0xfe5fffe0u) == 0xf84d0500u) {
            bool P = (insn >> 24) & 1u, U = (insn >> 23) & 1u, W = (insn >> 21) & 1u;
            uint32_t mode = insn & ARM_CPSR_MODE_MASK;

            /* SRS is undefined in User mode and has no meaningful SPSR in
             * System mode. Treat the latter's architecturally unpredictable
             * case like the other unpredictable encodings this core refuses,
             * rather than fabricating an SPSR from CPSR. */
            uint32_t cur_mode = c->cpsr & ARM_CPSR_MODE_MASK;
            if (cur_mode == ARM_MODE_USR || cur_mode == ARM_MODE_SYS)
                return ARM_UNDEFINED;
            if (!arm_mode_is_valid(mode)) return ARM_UNDEFINED;

            arm_bank_t tb = arm_bank_of_mode(mode);
            arm_bank_t cur = arm_bank_of_mode(c->cpsr);

            /* The target mode's SP: live in r13 if that is the current bank. */
            uint32_t sp = (tb == cur) ? c->r[13] : c->bank_r13[tb];
            uint32_t base = U ? (P ? sp + 4u : sp) : (P ? sp - 8u : sp - 4u);

            if (!prepare_multiword_address(c, &base, 4u, true)) {
                return take_pending_data_abort(c, pc);
            }

            mem_w32(c, base, c->r[14]);
            if (c->abort_pending) return take_pending_data_abort(c, pc);
            mem_w32(c, base + 4u, c->spsr[cur]);
            if (c->abort_pending) return take_pending_data_abort(c, pc);

            if (W) {
                uint32_t wb = U ? sp + 8u : sp - 8u;
                if (tb == cur) c->r[13] = wb; else c->bank_r13[tb] = wb;
            }
            c->r[15] = next;
            return ARM_OK;
        }

        /*
         * RFE — Return From Exception. Loads PC and CPSR from a base register.
         *   1111 100 P U 0 W 1 nnnn 0000 1010 0000 0000
         */
        if ((insn & 0xfe50ffffu) == 0xf8100a00u) {
            bool P = (insn >> 24) & 1u, U = (insn >> 23) & 1u, W = (insn >> 21) & 1u;
            unsigned rn = (insn >> 16) & 0xfu;

            /* RFE writes the complete CPSR, including its mode bits, and is a
             * privileged instruction. Checking before either memory access is
             * essential: a User-mode RFE must not read attacker-selected MMIO
             * before being rejected. */
            if (!cpu_is_priv(c)) return ARM_UNDEFINED;
            if (rn == 15u) return ARM_UNDEFINED;

            uint32_t sp = c->r[rn];
            uint32_t base = U ? (P ? sp + 4u : sp) : (P ? sp - 8u : sp - 4u);

            if (!prepare_multiword_address(c, &base, 4u, false)) {
                return take_pending_data_abort(c, pc);
            }

            uint32_t new_pc = mem_r32(c, base);
            if (c->abort_pending) return take_pending_data_abort(c, pc);
            uint32_t new_cpsr = mem_r32(c, base + 4u);
            if (c->abort_pending) return take_pending_data_abort(c, pc);

            if (!arm_mode_is_valid(new_cpsr)) return ARM_UNDEFINED;
            if ((new_cpsr & ARM_CPSR_T) == 0u && (new_pc & 2u) != 0u)
                return ARM_UNDEFINED;

            if (W) c->r[rn] = U ? sp + 8u : sp - 8u;
            arm_set_mode(c, new_cpsr);
            c->cpsr = (c->cpsr & ARM_CPSR_MODE_MASK) | (new_cpsr & ~ARM_CPSR_MODE_MASK);
            /* Align for the state the restored CPSR selects, not always to a
             * halfword: returning into ARM code must land on a word boundary.
             * Same family of bug as the MOVS pc,lr path — see
             * exec_data_processing. */
            c->r[15] = new_pc & (uint32_t)((c->cpsr & ARM_CPSR_T) ? ~1u : ~3u);
            return ARM_OK;
        }

        /*
         * SETEND — select the data endianness for loads and stores.
         *   1111 0001 0000 0001 0000 0000 E000 0000
         * This core, the bus, and the guest are all little-endian, so SETEND LE
         * is genuinely a no-op and executing it is correct. SETEND BE is not:
         * we do not model a big-endian data path, so honouring it would mean
         * silently doing the wrong thing on every subsequent load. It keeps
         * trapping, which is the honest answer.
         */
        if ((insn & 0xfffffdffu) == 0xf1010000u) {
            if (insn & (1u << 9)) return ARM_UNDEFINED;   /* SETEND BE */
            c->r[15] = next;
            return ARM_OK;
        }
        /* The Advanced SIMD spaces (0xF2/0xF3 data processing, 0xF4 element
         * and structure load/store) live here, in the unconditional space, so
         * the lazy-VFP discrimination has to be applied on this arm too. */
        return undefined_instruction(c, pc, insn);
    }

    /* AL is overwhelmingly the common case and cannot depend on CPSR.  Avoid
     * extracting all four flags and entering the condition switch for it. */
    if (cond != 0xeu && !arm_cond_passed(c, cond)) {
        c->r[15] = next;
        return ARM_OK;
    }

    if (c->arch == ARM_ARCH_V4T && !v4t_a32_supported(c, insn)) {
        c->cycles--;
        return ARM_UNDEFINED;
    }

    /* Coarse top-level decode. This intentionally covers only the encodings
     * M1 implements; anything else returns ARM_UNDEFINED so the harness/log
     * can show us exactly which instruction to implement next. */
    /*
     * DATA PROCESSING WITH AN IMMEDIATE, HOISTED, BECAUSE CHAIN DEPTH COSTS.
     *
     * Data processing is the commonest class of ARM instruction there is, and
     * before this it was the LAST arm below -- about twenty-five comparisons
     * deep, where LDR/STR leaves at six. Thumb dispatches through a switch on
     * insn>>12 instead of a chain, and insnbench measured ARM at 0.58 of Thumb
     * on comparable loops. Hoisting this one arm moved that to 0.86: the same
     * loop went 10.95 -> 17.01 M insn/s, about 1.48x, with 54 tests passing.
     *
     * SO DEPTH IS A REAL COST, and that is worth stating carefully because it
     * looks at first like it contradicts a result already recorded in
     * docs/hotpath.md -- "decode scatter is free", measured as a ten-position
     * mixed loop running no slower than a one-position loop. It does not.
     * That experiment varied WHICH arm each instruction leaves by, holding the
     * distances roughly alike; this one changes HOW FAR the commonest arm is.
     * Scatter is free. Depth is not. Both are true.
     *
     * BOTH FORMS ARE HOISTED, immediate and register, because the register
     * form was no better off: it sat behind the whole LDREX/STREX/SWP family,
     * about twelve further comparisons, and `MOV rd, rn, LSL #1` is every bit
     * as common as `ADD rd, rn, #1`.
     *
     * THE GUARD IS EXACT, and it is the ARM decode rule written out rather
     * than an approximation of it. Bits 27-26 == 00 is the data-processing
     * encoding space. Exactly two things live inside it that are not data
     * processing, and each is excluded by name:
     *
     *   - the MISCELLANEOUS space, op1 == 10xx0, i.e. bit24 set with bit23 and
     *     bit20 clear. That is MSR, MRS, BX, BLX(reg), CLZ, the saturating
     *     add/subtracts, the DSP multiplies and BKPT.
     *   - MULTIPLY and EXTRA LOAD/STORE, which are bits 7 and 4 both set, in
     *     the register half only. That is MUL, UMULL, LDRH/STRH/LDRD/STRD,
     *     the exclusives and SWP.
     *
     * Every arm between here and the original catch-all that could match bits
     * 27-25 == 000 was checked to require (insn & 0x90) == 0x90, so none of
     * them can be swallowed. Anything this declines reaches its original arm
     * unchanged, which is what makes the hoist a reordering rather than a
     * reinterpretation.
     *
     * This is a first cut at the shape, not the end of it. The rest of the
     * chain is still linear, and the principled fix is to dispatch on bits
     * 27-25 the way the Thumb decoder dispatches on insn>>12.
     */
    if ((insn & 0x0c000000u) == 0x00000000u &&        /* the DP encoding space */
        (insn & 0x01900000u) != 0x01000000u &&        /* not misc: MSR/BX/CLZ/DSP */
        !((insn & 0x0e000000u) == 0x00000000u &&
          (insn & 0x00000090u) == 0x00000090u)) {     /* not multiply/extra-ls */
        st = exec_data_processing(c, pc, insn, &next);
    } else if ((insn & 0x0f000000u) == 0x0a000000u ||
        (insn & 0x0f000000u) == 0x0b000000u) {           /* B / BL */
        st = exec_branch(c, pc, insn, &next);
    } else if ((insn & 0x0fc000f0u) == 0x00000090u) {     /* MUL / MLA */
        st = exec_multiply(c, pc, insn);
    } else if ((insn & 0x0ff000f0u) == 0x00600090u) {     /* MLS A1, ARMv6T2+ */
        unsigned rd = (insn >> 16) & 15u, ra = (insn >> 12) & 15u;
        unsigned rm = (insn >> 8) & 15u, rn = insn & 15u;
        if (!arm_arch_has_a32_mls(c->arch) || rd == 15u || ra == 15u ||
            rm == 15u || rn == 15u) return ARM_UNDEFINED;
        /* A32 permits SP. Unsigned arithmetic retains the low word even
         * when the product overflows or the destination aliases a source. */
        c->r[rd] = c->r[ra] - c->r[rn] * c->r[rm];
        st = ARM_OK;
    } else if ((insn & 0x0f8000f0u) == 0x00800090u) {     /* UMULL/UMLAL/SMULL/SMLAL */
        st = exec_multiply_long(c, pc, insn);
    } else if ((insn & 0x0f900090u) == 0x01000080u) {     /* ARMv5TE DSP multiplies */
        st = exec_dsp_multiply(c, insn);
    } else if ((insn & 0x0e000000u) == 0x06000000u &&
               (insn & 0x00000010u) != 0) {
        /* bits[27:25]==011 with bit4==1 is the ARMv6 media space. The extend
         * and byte-reverse families are implemented; the rest still trap, so
         * they are named rather than silently mis-executed as loads/stores. */
        st = exec_media(c, pc, insn);
    } else if ((insn & 0x0c000000u) == 0x04000000u) {     /* single data transfer */
        st = exec_single_transfer(c, pc, insn, &next);
    } else if ((insn & 0x0e000000u) == 0x08000000u) {     /* LDM / STM */
        st = exec_block_transfer(c, pc, insn, &next);
    } else if ((insn & 0x0e000000u) == 0x00000000u &&
               (insn & 0x00000090u) == 0x00000090u &&
               (insn & 0x00000060u) != 0x00000000u) {
        /* bits[6:5] != 00 -> extra load/store (LDRH/STRH/LDRSB/LDRSH, LDRD/STRD) */
        st = exec_extra_transfer(c, pc, insn, &next);
    } else if (c->arch == ARM_ARCH_V7_CORTEX_A8 && (insn & 0x0f8000f0u) == 0x01800090u) {
        st = exec_a8_exclusive(c, insn, false);
    } else if ((insn & 0x0ff00ff0u) == 0x01900f90u) {     /* LDREX Rd,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        if (rn == 15u || rd == 15u) { st = ARM_UNDEFINED; }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 4u, false, &st)) {
                uint32_t v = mem_r32(c, addr);
                if (!c->abort_pending) {
                    c->r[rd] = v;
                    c->excl_valid = true;      /* tag the address as exclusive */
                    c->excl_addr  = addr;
                }
            }
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01800f90u) {     /* STREX Rd,Rm,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        if (rn == 15u || rd == 15u || rm == 15u || rd == rn || rd == rm) {
            st = ARM_UNDEFINED;
        }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 4u, true, &st)) {
                /* The base ARMv6 STREX performs its write translation before
                 * consulting the local monitor. A stale/cleared monitor cannot
                 * turn an unmapped or read-only VA into a harmless status=1. */
                uint32_t ignored_pa;
                uint32_t fsr = arm_mmu_translate(c, addr, ARM_ACCESS_WRITE,
                                                 cpu_is_priv(c), &ignored_pa);
                if (fsr != 0u) {
                    note_abort(c, fsr, addr);
                } else if (c->excl_valid && c->excl_addr == addr) {
                    mem_w32(c, addr, c->r[rm]);
                    if (!c->abort_pending) c->r[rd] = 0;  /* 0 = stored */
                } else {
                    c->r[rd] = 1;                         /* 1 = failed */
                }
                /* Keep the monitor for an explicit host retry. Guest aborts
                 * retain the existing monitor-consumption behavior. */
                if (!arm_bus_access_failed(c->bus)) c->excl_valid = false;
            }
        }
    /*
     * The rest of the ARMv6K exclusive family. These are not exotic: the real
     * kernel's 64-bit atomics go through LDREXD/STREXD (OSAddAtomic64 is the
     * first one the boot reaches), and the byte and halfword forms appear
     * throughout the prelinked kexts. Rd must be even for the doubleword
     * forms, which pair Rd with Rd+1.
     */
    } else if ((insn & 0x0ff00ff0u) == 0x01b00f90u) {     /* LDREXD Rd,Rd+1,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        if (rn == 15u || rd & 1u || rd == 14u) { st = ARM_UNDEFINED; }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 8u, false, &st)) {
                uint32_t lo = mem_r32(c, addr);
                if (!c->abort_pending) {
                    uint32_t hi = mem_r32(c, addr + 4u);
                    if (!c->abort_pending) {
                        c->r[rd] = lo; c->r[rd + 1] = hi;
                        c->excl_valid = true;
                        c->excl_addr  = addr;
                    }
                }
            }
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01a00f90u) {     /* STREXD Rd,Rm,Rm+1,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        if (rn == 15u || rd == 15u || rm & 1u || rm == 14u ||
            rd == rn || rd == rm || rd == rm + 1u) {
            st = ARM_UNDEFINED;
        }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 8u, true, &st)) {
                if (c->excl_valid && c->excl_addr == addr) {
                    mem_w32(c, addr, c->r[rm]);
                    if (!c->abort_pending) {
                        mem_w32(c, addr + 4u, c->r[rm + 1u]);
                        if (!c->abort_pending) c->r[rd] = 0;
                    }
                } else {
                    c->r[rd] = 1;
                }
                if (!arm_bus_access_failed(c->bus)) c->excl_valid = false;
            }
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01d00f90u) {     /* LDREXB Rd,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        if (rn == 15u || rd == 15u) { st = ARM_UNDEFINED; }
        else {
            uint32_t addr = c->r[rn];
            uint32_t v = mem_r8(c, addr);
            if (!c->abort_pending) {
                c->r[rd] = v;
                c->excl_valid = true;
                c->excl_addr  = addr;
            }
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01c00f90u) {     /* STREXB Rd,Rm,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        if (rn == 15u || rd == 15u || rm == 15u || rd == rn || rd == rm) {
            st = ARM_UNDEFINED;
        }
        else {
            uint32_t addr = c->r[rn];
            if (c->excl_valid && c->excl_addr == addr) {
                mem_w8(c, addr, (uint8_t)c->r[rm]);
                if (!c->abort_pending) c->r[rd] = 0;
            } else {
                c->r[rd] = 1;
            }
            if (!arm_bus_access_failed(c->bus)) c->excl_valid = false;
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01f00f90u) {     /* LDREXH Rd,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        if (rn == 15u || rd == 15u) { st = ARM_UNDEFINED; }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 2u, false, &st)) {
                uint32_t v = mem_r16(c, addr);
                if (!c->abort_pending) {
                    c->r[rd] = v;
                    c->excl_valid = true;
                    c->excl_addr  = addr;
                }
            }
        }
    } else if ((insn & 0x0ff00ff0u) == 0x01e00f90u) {     /* STREXH Rd,Rm,[Rn] */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        if (rn == 15u || rd == 15u || rm == 15u || rd == rn || rd == rm) {
            st = ARM_UNDEFINED;
        }
        else {
            uint32_t addr = c->r[rn];
            if (prepare_sync_address(c, addr, 2u, true, &st)) {
                if (c->excl_valid && c->excl_addr == addr) {
                    mem_w16(c, addr, (uint16_t)c->r[rm]);
                    if (!c->abort_pending) c->r[rd] = 0;
                } else {
                    c->r[rd] = 1;
                }
                if (!arm_bus_access_failed(c->bus)) c->excl_valid = false;
            }
        }
    /*
     * SWP/SWPB — the pre-ARMv6 atomic. Deprecated in favour of LDREX/STREX but
     * still present in shipping code of this vintage. On a single core an
     * uninterrupted read-then-write is a faithful implementation.
     */
    } else if ((insn & 0x0fb00ff0u) == 0x01000090u) {     /* SWP / SWPB */
        unsigned rn = (insn >> 16) & 0xfu, rd = (insn >> 12) & 0xfu;
        unsigned rm = insn & 0xfu;
        bool byte = (insn >> 22) & 1u;
        if (rn == 15u || rd == 15u || rm == 15u || rn == rm || rn == rd) {
            st = ARM_UNDEFINED;
        }
        else {
            uint32_t addr = c->r[rn];
            bool access = true;
            if (!byte && (addr & 3u) != 0u &&
                (cpu_unaligned_support(c) || (c->cp15.sctlr & ARM_SCTLR_A) != 0u)) {
                note_alignment_abort(c, addr, true);
                access = false;
            }
            if (access) {
                /* With U=0,A=0, mem_r32 performs the legacy aligned read plus
                 * rotate and mem_w32 performs the aligned unrotated write. */
                uint32_t old = byte ? mem_r8(c, addr) : mem_r32(c, addr);
                if (!c->abort_pending) {
                    if (byte) mem_w8(c, addr, (uint8_t)c->r[rm]);
                    else      mem_w32(c, addr, c->r[rm]);
                    if (!c->abort_pending) c->r[rd] = old;
                }
            }
        }
    } else if ((insn & 0x0e000000u) == 0x00000000u &&
               (insn & 0x00000090u) == 0x00000090u) {
        /* Remaining multiply/synchronisation extension space after the exact
         * MUL, long-multiply, exclusive, and SWP decoders above.
         * bits[27:25]==000, bit7==1, bit4==1. The bit25==0
         * requirement (mask 0x0e000000, not 0x0c000000) is essential: immediate
         * data-processing sets bit25 and its imm8 may itself have bits 7 and 4
         * set (e.g. MOV r0,#0x90), so it must NOT be trapped here. The ARMv5TE
         * DSP multiplies have bit4==0 and are decoded explicitly above. Any
         * encoding left here is unsupported/reserved, so trap rather than
         * corrupting architectural state. */
        st = ARM_UNDEFINED;
    } else if ((insn & 0x0f000010u) == 0x0e000010u) {     /* MCR / MRC (CP15) */
        st = exec_coprocessor(c, pc, insn);
    } else if ((insn & 0x0f000e10u) == 0x0e000a00u ||     /* VFP CDP          */
               (insn & 0x0e000e00u) == 0x0c000a00u) {     /* VFP LDC/STC/MCRR */
        /* The rest of the VFP11 encoding space. The MCR/MRC form came back
         * from exec_coprocessor above; these three groups have no CP15
         * counterpart and so reach the unit directly. */
        st = vfp_execute(c, pc, insn, &g_vfp_bus);
    } else if ((insn & 0x0f000000u) == 0x0f000000u) {     /* SWI / SVC */
        arm_svc_result_t result = privileged_svc_result(c, pc, insn);
        if (result == ARM_SVC_ERROR) return ARM_HALT;
        if (result == ARM_SVC_REDIRECTED)
            next = c->r[15];
        else if (result != ARM_SVC_HANDLED)
            take_exception(c, ARM_VEC_SWI, ARM_MODE_SVC, pc + 4, false, &next);
    } else if ((insn & 0x0c000000u) == 0x00000000u) {     /* data processing / PSR */
        st = exec_data_processing(c, pc, insn, &next);
    } else {
        st = ARM_UNDEFINED;
    }

    /* A translation fault latched during the instruction becomes a data abort.
     * LR_abt is the aborting instruction's address + 8, per the architecture. */
    if (c->abort_pending) return take_pending_data_abort(c, pc);
    if (arm_bus_access_failed(c->bus)) return halt_failed_instruction(c);

    /* Every ARM-state encoding we declined funnels through here, wherever in
     * the decode tree it was rejected — the CDP, LDC/STC and MCRR/MRRC forms
     * of VFP all fall out of the bottom of the tree, and MCR/MRC comes back
     * from exec_coprocessor. One choke point, one rule. */
    if (st == ARM_GUEST_UNDEFINED) return take_undefined_instruction(c, pc);
    if (st == ARM_UNDEFINED) {
        if (c->arch == ARM_ARCH_V4T) { c->cycles--; return ARM_UNDEFINED; }
        return undefined_instruction(c, pc, insn);
    }

    if (st == ARM_OK) c->r[15] = next;
    return st;
}
