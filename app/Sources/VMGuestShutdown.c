/* S5LBox virtual power switch for the emulated 7E18 board.
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 *
 * XNU must stop userspace, sync the volume and command the PMU. Deliver
 * the switch through the guest's deferred work queue, then let launchd
 * perform its ordinary shutdown. Starting a second shutdown in parallel
 * races launchd (especially during startup fsck) and can reboot the board.
 * No new guest instructions, on-disk driver, USB service or display input.
 */
#include "VMGuestShutdown.h"
#include "bringup.h"
#include "sha256.h"
#include <string.h>

/* Stock 7E18 and Whited00r 7.1 Normal share these live Thumb windows.
 * Check the guest's actual mappings even for restored/custom images. */
#define CLOCK_RETURN    UINT32_C(0xc006b5d4)
#define DEFER_WORK      UINT32_C(0xc002aec0)
#define WORKER_RETURN   UINT32_C(0xc002ad09)
#define POWER_CALLBACK  UINT32_C(0xc0153f8c)
#define SIGNAL_INIT     UINT32_C(0xc0127278)
#define SHUTDOWN_ENTRY  UINT32_C(0xc0125cd8)
#define REBOOT_RETURN   UINT32_C(0xc012df8f)
#define INIT_PROC       UINT32_C(0xc023677c)
#define GUEST_SIGTERM   15u
#define GUEST_RB_BOOT   1u
#define GUEST_RB_HALT   8u

static const uint8_t *mapped(s5l8900_t *m, uint32_t va, arm_access_t access) {
    uint32_t pa;
    if (!m->ram || arm_mmu_translate(&m->cpu, va, access, true, &pa) ||
        pa < m->ram_base || (uint64_t)(pa - m->ram_base) + 4u > m->ram_size)
        return NULL;
    return m->ram + (pa - m->ram_base);
}

static bool board_supported(s5l8900_t *m) {
    static const uint32_t windows[] = {
        0xc002ac00, 0xc006b400, 0xc0125c00, 0xc0126000,
        0xc0127000, 0xc012dc00, 0xc0153c00
    };
    static const uint8_t expected[32] = {
        0xe3,0x92,0x35,0xca,0x86,0xe6,0xf4,0xa3,
        0xd3,0x4f,0x88,0x36,0x51,0x15,0x0c,0xfb,
        0x91,0xe0,0x46,0x8d,0xd0,0x33,0xb7,0xc4,
        0xcd,0x55,0x12,0x41,0x77,0x8f,0xc4,0x9b
    };
    ios3_sha256_context_t hash;
    uint8_t digest[32];
    if (!m->ram || m->ram_base != S5L_BRINGUP_PHYS_BASE ||
        m->ram_size != S5L_BRINGUP_RAM_SIZE ||
        m->cpu.arch != ARM_ARCH_V6_ARM1176 || !ios3_sha256_init(&hash))
        return false;
    for (unsigned i = 0; i < sizeof windows / sizeof *windows; ++i) {
        uint32_t va = windows[i];
        const uint8_t *code = mapped(m, va, ARM_ACCESS_FETCH);
        if (code != m->ram + (va - 0xc0000000u) ||
            !ios3_sha256_update(&hash, code, 1024u)) return false;
    }
    return ios3_sha256_final(&hash, digest) &&
           !memcmp(digest, expected, sizeof digest);
}

static uint32_t kernel_word(s5l8900_t *m, uint32_t va) {
    const uint8_t *p = mapped(m, va, ARM_ACCESS_READ);
    if (!p) return 0u;
    return p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

static bool is_init(s5l8900_t *m, uint32_t proc) {
    /* proc_pid reads the word at +8 on this kernel. */
    return proc >= 0xc0000000u && proc <= UINT32_MAX - 12u && !(proc & 3u) &&
           proc == kernel_word(m, INIT_PROC) && kernel_word(m, proc + 8u) == 1u;
}

static bool power_event(void *opaque) {
    vm_guest_shutdown_t *s = opaque;
    s5l8900_t *m = s->machine;
    arm_cpu_t *cpu = &m->cpu;
    uint32_t *r = cpu->r;
    uint32_t mode = cpu->cpsr & ARM_CPSR_MODE_MASK;
    if (!(cpu->cpsr & ARM_CPSR_T)) return false;
    if (r[15] == CLOCK_RETURN && mode == ARM_MODE_IRQ &&
        (cpu->cpsr & ARM_CPSR_I) && !s->queued &&
        s->state == VM_SHUTDOWN_WAITING) {
        if (!board_supported(m) || !is_init(m, s->init_proc)) {
            s->state = VM_SHUTDOWN_UNAVAILABLE;
            return false;
        }
        /* rtclock_intr has finished etimer_intr. Its caller return address
         * is stacked, the argument registers are dead, and the epilogue
         * remains intact. Only queue work here, never block in the IRQ.
         * The board's md_prepare_for_shutdown callback is a no-op (bx lr)
         * on this profile. Late work after a canceled request stays inert. */
        s->queued = true;
        r[0] = POWER_CALLBACK | 1u;
        r[1] = s->tag;
        r[2] = 1u;
        r[14] = CLOCK_RETURN | 1u;
        r[15] = DEFER_WORK;
        return true;
    }
    if (mode != ARM_MODE_SVC || (cpu->cpsr & ARM_CPSR_I)) return false;
    if (r[15] == POWER_CALLBACK && r[14] == WORKER_RETURN &&
        s->state == VM_SHUTDOWN_WAITING && s->queued &&
        r[0] == s->tag && r[1] == 0u) {
        if (!board_supported(m) || !is_init(m, s->init_proc)) {
            s->state = VM_SHUTDOWN_UNAVAILABLE;
            return false;
        }
        /* launchd owns service ordering. In particular, it can finish a
         * filesystem check before entering the kernel's shutdown path. */
        r[0] = s->init_proc;
        r[1] = GUEST_SIGTERM;
        r[15] = SIGNAL_INIT;
        s->state = VM_SHUTDOWN_NOTIFIED;
        return true;
    }
    if (r[15] == SHUTDOWN_ENTRY && r[14] == REBOOT_RETURN &&
        s->state == VM_SHUTDOWN_NOTIFIED && r[0] == GUEST_RB_BOOT &&
        (r[1] == 0u || r[1] == GUEST_RB_HALT)) {
        /* launchd defaults to auto-reboot after SIGTERM. Select a full
         * power-off instead. Execute boot() itself, including normal sync
         * and unmount. Only the PMU can confirm that shutdown completed. */
        if (!board_supported(m)) {
            s->state = VM_SHUTDOWN_UNAVAILABLE;
            return false;
        }
        r[1] = GUEST_RB_HALT;
        s->state = VM_SHUTDOWN_HALTING;
    }
    return false;
}

void vm_guest_shutdown_init(vm_guest_shutdown_t *s, s5l8900_t *machine,
                            uint64_t now_ms) {
    memset(s, 0, sizeof *s);
    s->machine = machine;
    s->started_ms = now_ms;
    s->tag = 0x53000000u | ((uint32_t)now_ms & 0x00ffffffu);
}

void vm_guest_shutdown_resume(vm_guest_shutdown_t *s, uint64_t paused_ms) {
    s->started_ms += paused_ms;
}

static void release_switch(vm_guest_shutdown_t *s) {
    s5l8900_t *m = s->machine;
    if (s->armed && m->pre_step_hook == power_event && m->pre_step_ctx == s) {
        s5l8900_set_pre_step_hook(m, s->previous_hook, s->previous_context,
            s->previous_hook ? s->previous_targets : NULL, s->previous_count);
        m->pre_step_matches = s->previous_matches;
        m->pre_step_handled = s->previous_handled;
    }
    s->armed = false;
}

void vm_guest_shutdown_detach(vm_guest_shutdown_t *s) {
    release_switch(s);
    if (s->previous_sleep && !s->machine->wfi_host_sleep)
        s5l8900_set_wfi_host_pacing(s->machine, s->previous_sleep,
                                    s->previous_sleep_context);
    s->previous_sleep = NULL;
}

static bool arm_switch(vm_guest_shutdown_t *s) {
    static const uint32_t targets[] = { CLOCK_RETURN, POWER_CALLBACK, SHUTDOWN_ENTRY };
    s5l8900_t *m = s->machine;
    if (!board_supported(m) || m->pre_step_target_count > S5L_PRE_STEP_TARGET_MAX)
        return false;
    s->init_proc = kernel_word(m, INIT_PROC);
    if (!is_init(m, s->init_proc)) return false;
    s->previous_hook = m->pre_step_hook;
    s->previous_context = m->pre_step_ctx;
    s->previous_count = m->pre_step_target_count;
    memcpy(s->previous_targets, m->pre_step_target, sizeof s->previous_targets);
    s->previous_matches = m->pre_step_matches;
    s->previous_handled = m->pre_step_handled;
    s->armed = s5l8900_set_pre_step_hook(m, power_event, s, targets,
                                         sizeof targets / sizeof *targets);
    return s->armed;
}

vm_shutdown_action_t vm_guest_shutdown_step(vm_guest_shutdown_t *s,
                                            uint64_t now_ms) {
    s5l8900_t *m = s->machine;
    if (!m || !m->ram) s->state = VM_SHUTDOWN_UNAVAILABLE;
    else if (s5l_pcf50635_in_standby(&m->pmu)) s->state = VM_SHUTDOWN_COMPLETE;
    else if (s->armed && (m->pre_step_ctx != s || m->pre_step_hook != power_event))
        s->state = VM_SHUTDOWN_UNAVAILABLE;
    else if (now_ms < s->started_ms || now_ms - s->started_ms >= 30000u)
        s->state = VM_SHUTDOWN_TIMEOUT;
    else if (s->state == VM_SHUTDOWN_WAITING && !s->armed) {
        /* Never signal PID 1 between its creation and its first exec.
         * Waiting for userspace also keeps a suspended guest out of the
         * handler until the retained-RAM wake path is complete. */
        if (s5l_pcf50635_in_hibernation(&m->pmu)) {
            if (!s->woke && s5l8900_hibernation_ready(m)) {
                s->woke = true;
                if (!s5l8900_wake_from_hibernation(m)) s->state = VM_SHUTDOWN_UNAVAILABLE;
            }
        } else if ((m->cpu.cpsr & ARM_CPSR_MODE_MASK) == ARM_MODE_USR &&
                   !arm_switch(s)) s->state = VM_SHUTDOWN_UNAVAILABLE;
    }
    /* As soon as launchd is notified, a service may spend its full exit
     * timeout waiting for a timer. Use normal unpaced WFI for that wait
     * too. The CPU still runs every instruction, and the board advances
     * only to the next hardware event while the CPU is idle. */
    if ((s->state == VM_SHUTDOWN_NOTIFIED || s->state == VM_SHUTDOWN_HALTING) &&
        !s->previous_sleep && m->wfi_host_sleep) {
        s->previous_sleep = m->wfi_host_sleep;
        s->previous_sleep_context = m->wfi_host_sleep_ctx;
        s5l8900_set_wfi_host_pacing(m, NULL, NULL);
    }
    if (s->state == VM_SHUTDOWN_HALTING) release_switch(s);
    else if (s->state > VM_SHUTDOWN_HALTING) vm_guest_shutdown_detach(s);
    return s->state;
}
