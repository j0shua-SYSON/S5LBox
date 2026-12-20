/* Portable power-switch tests. No firmware bytes are distributed.
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed. */
#include "VMGuestShutdown.h"
#include "bringup.h"
#include "macho.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned checks, failures;
#define CHECK(c, msg) do { checks++; if (!(c)) { failures++; puts(msg); } } while (0)

static bool other_hook(void *ctx) { (void)ctx; return false; }
static bool sleep_host(void *ctx, uint64_t ns) { (void)ns; return ctx != NULL; }

static void set_word(s5l8900_t *m, unsigned offset, uint32_t word) {
    for (unsigned i = 0; i < 4; ++i) m->ram[offset + i] = (uint8_t)(word >> (8u * i));
}

/* A minimal ARMv6 kernel direct map, built from scratch. */
static void map_board(s5l8900_t *m) {
    for (unsigned i = 0; i < 4; ++i)
        set_word(m, 0x4000u + (0xc00u + i) * 4u,
                 (m->ram_base + (i << 20)) | 0xc02u);
    m->cpu.cp15.ttbr0 = m->ram_base + 0x4000u;
    m->cpu.cp15.ttbcr = 0u;
    m->cpu.cp15.dacr = 3u;
    m->cpu.cp15.sctlr |= ARM_SCTLR_M;
    arm_mmu_tlb_flush(&m->cpu);
    set_word(m, 0x23677cu, 0xc0300000u);
    set_word(m, 0x300008u, 1u);
}

static void test_boundaries(s5l8900_t *m) {
    vm_guest_shutdown_t s;
    vm_guest_shutdown_init(&s, NULL, 0);
    CHECK(vm_guest_shutdown_step(&s, 0) == VM_SHUTDOWN_UNAVAILABLE,
          "absent machine accepted");
    vm_guest_shutdown_init(&s, m, 100);
    m->cpu.cpsr = ARM_MODE_SVC;
    CHECK(vm_guest_shutdown_step(&s, 101) == VM_SHUTDOWN_WAITING &&
          !m->pre_step_hook, "queued shutdown before userspace");
    m->pmu.regs[PCF50635_OOCSHDWN] = PCF50635_OOCSHDWN_GO_STANDBY;
    CHECK(vm_guest_shutdown_step(&s, 102) == VM_SHUTDOWN_WAITING,
          "unwritten register counted as a guest command");
    m->pmu.written[PCF50635_OOCSHDWN] = 1u;
    m->pmu.regs[PCF50635_OOCSHDWN] = PCF50635_OOCSHDWN_GO_HIBERNATE;
    CHECK(vm_guest_shutdown_step(&s, 200) == VM_SHUTDOWN_WAITING && !s.woke,
          "sleep transition was mistaken for standby or interrupted");
    vm_guest_shutdown_resume(&s, 40000);
    CHECK(vm_guest_shutdown_step(&s, 70099) == VM_SHUTDOWN_WAITING,
          "background time expired the request");
    CHECK(vm_guest_shutdown_step(&s, 70100) == VM_SHUTDOWN_TIMEOUT &&
          s5l_pcf50635_in_hibernation(&m->pmu), "timeout forced power off");
    m->pmu.regs[PCF50635_OOCSHDWN] = 0;
    CHECK(s5l8900_set_wfi_host_pacing(m, sleep_host, m), "idle pacing failed");
    vm_guest_shutdown_init(&s, m, 12);
    s.state = VM_SHUTDOWN_NOTIFIED;
    CHECK(vm_guest_shutdown_step(&s, 100) == VM_SHUTDOWN_NOTIFIED &&
          !m->wfi_host_sleep, "service exit still waits on host sleep");
    CHECK(vm_guest_shutdown_step(&s, 30012) == VM_SHUTDOWN_TIMEOUT &&
          m->wfi_host_sleep == sleep_host && m->wfi_host_sleep_ctx == m &&
          !s5l_pcf50635_in_standby(&m->pmu), "timeout lost interactive pacing");
    s5l8900_set_wfi_host_pacing(m, NULL, NULL);
    vm_guest_shutdown_init(&s, m, 100);
    CHECK(vm_guest_shutdown_step(&s, 99) == VM_SHUTDOWN_TIMEOUT,
          "backward clock allowed a request");
    m->pmu.regs[PCF50635_OOCSHDWN] = PCF50635_OOCSHDWN_GO_STANDBY;
    CHECK(vm_guest_shutdown_step(&s, 99999) == VM_SHUTDOWN_COMPLETE &&
          !m->pre_step_hook, "standby did not supersede the timeout");
    m->pmu.regs[PCF50635_OOCSHDWN] = 0;
    m->cpu.cpsr = ARM_MODE_USR;
    vm_guest_shutdown_init(&s, m, 0);
    CHECK(vm_guest_shutdown_step(&s, 1) == VM_SHUTDOWN_UNAVAILABLE,
          "unmapped board accepted");
    map_board(m);
    uint32_t target = 0x1000u;
    CHECK(s5l8900_set_pre_step_hook(m, other_hook, m, &target, 1u), "set existing policy");
    vm_guest_shutdown_init(&s, m, 110);
    CHECK(vm_guest_shutdown_step(&s, 111) == VM_SHUTDOWN_UNAVAILABLE &&
          m->pre_step_hook == other_hook && !m->pmu.regs[PCF50635_OOCSHDWN],
          "an unknown image changed the board or its power state");
}

/* Optional, local fixture. Use only the already imported kernel's text.
 * Exercise the actual MMU, code-window checks and event dispatch. */
static bool load_text(s5l8900_t *m, const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) return false;
    const size_t len = 7942144;
    uint8_t *file = malloc(len);
    macho_t image;
    bool ok = file && fread(file, 1, len, f) == len && fgetc(f) == EOF &&
              macho_parse(file, len, &image) == MACHO_OK;
    fclose(f);
    const macho_segment_t *code = ok ? macho_segment(&image, "__TEXT") : NULL;
    ok = code && code->vmaddr >= 0xc0000000u &&
         (uint64_t)(code->vmaddr - 0xc0000000u) + code->filesize <= m->ram_size;
    if (ok) memcpy(m->ram + (code->vmaddr - 0xc0000000u),
                   file + code->fileoff, code->filesize);
    free(file);
    return ok;
}

static void test_private_board(s5l8900_t *m, const char *path) {
    bool loaded = load_text(m, path);
    CHECK(loaded, "could not load local kernel text");
    if (!loaded) return;
    map_board(m);
    CHECK(s5l8900_set_wfi_host_pacing(m, sleep_host, m), "cannot enable idle pacing");
    vm_guest_shutdown_t s;
    m->cpu.cpsr = ARM_MODE_USR;
    m->pre_step_matches = 73;
    m->pre_step_handled = 15;
    set_word(m, 0x300008u, 2);
    vm_guest_shutdown_init(&s, m, 12);
    CHECK(vm_guest_shutdown_step(&s, 15) == VM_SHUTDOWN_UNAVAILABLE,
          "accepted a non-init process");
    set_word(m, 0x300008u, 1);
    vm_guest_shutdown_init(&s, m, 120);
    CHECK(vm_guest_shutdown_step(&s, 125) == VM_SHUTDOWN_WAITING && s.armed &&
          m->wfi_host_sleep == sleep_host,
          "verified guest did not arm the power switch");
    if (!s.armed) return;
    uint32_t *r = m->cpu.r;
    r[15] = 0xc006b5d4u;
    m->cpu.cpsr = ARM_MODE_USR | ARM_CPSR_T;
    CHECK(!m->pre_step_hook(m->pre_step_ctx) && !s.queued, "user PC queued work");
    m->cpu.cpsr = ARM_MODE_IRQ | ARM_CPSR_I | ARM_CPSR_T;
    CHECK(m->pre_step_hook(m->pre_step_ctx) && s.queued &&
          r[0] == 0xc0153f8du && r[1] == s.tag && r[2] == 1u &&
          r[14] == 0xc006b5d5u && r[15] == 0xc002aec0u, "deferred work ABI");
    r[15] = 0xc006b5d4u;
    CHECK(!m->pre_step_hook(m->pre_step_ctx), "duplicate IRQ scheduled twice");
    m->cpu.cpsr = ARM_MODE_SVC | ARM_CPSR_T;
    r[15] = 0xc0153f8cu;
    r[14] = 0xc002ad09u;
    r[0] = s.tag + 1u;
    r[1] = 0;
    CHECK(!m->pre_step_hook(m->pre_step_ctx), "stale work item accepted");
    r[0] = s.tag;
    CHECK(m->pre_step_hook(m->pre_step_ctx) && r[0] == 0xc0300000u &&
          r[1] == 15 && r[15] == 0xc0127278u && s.state == VM_SHUTDOWN_NOTIFIED,
          "service manager was not notified");
    CHECK(vm_guest_shutdown_step(&s, 600) == VM_SHUTDOWN_NOTIFIED &&
          !m->wfi_host_sleep && s.armed, "missed service exit timer window");
    r[15] = 0xc0125cd8u;
    r[0] = 1;
    r[1] = 0;
    CHECK(!m->pre_step_hook(m->pre_step_ctx) && r[1] == 0,
          "unrelated shutdown call redirected");
    r[14] = 0xc012df8fu;
    r[1] = 4;
    CHECK(!m->pre_step_hook(m->pre_step_ctx) && r[1] == 4,
          "unexpected flags rewritten");
    r[1] = 0;
    CHECK(!m->pre_step_hook(m->pre_step_ctx) && r[1] == 8 &&
          r[15] == 0xc0125cd8u, "normal kernel shutdown was skipped");
    CHECK(vm_guest_shutdown_step(&s, 700) == VM_SHUTDOWN_HALTING &&
          !s.armed && !m->wfi_host_sleep &&
          m->pre_step_hook == other_hook && m->pre_step_ctx == m &&
          s5l8900_pre_step_target(m, 0x1000u) &&
          m->pre_step_matches == 73 && m->pre_step_handled == 15,
          "shutdown reported success early or lost prior policy");
    m->pmu.regs[PCF50635_OOCSHDWN] = PCF50635_OOCSHDWN_GO_STANDBY;
    CHECK(vm_guest_shutdown_step(&s, 810) == VM_SHUTDOWN_COMPLETE, "no PMU completion");
    CHECK(m->wfi_host_sleep == sleep_host && m->wfi_host_sleep_ctx == m,
          "shutdown lost host pacing policy");
    m->pmu.regs[PCF50635_OOCSHDWN] = 0;
    m->cpu.cpsr = ARM_MODE_USR;
    vm_guest_shutdown_init(&s, m, 1000);
    CHECK(vm_guest_shutdown_step(&s, 1001) == VM_SHUTDOWN_WAITING && s.armed,
          "cannot arm second request");
    CHECK(vm_guest_shutdown_step(&s, 31000) == VM_SHUTDOWN_TIMEOUT &&
          !s.armed && m->pre_step_hook == other_hook, "timeout leaked callback");
    vm_guest_shutdown_init(&s, m, 32000);
    CHECK(vm_guest_shutdown_step(&s, 32001) == VM_SHUTDOWN_WAITING, "rearm failed");
    m->ram[0x6b5d4u] ^= 1;
    m->cpu.cpsr = ARM_MODE_IRQ | ARM_CPSR_I | ARM_CPSR_T;
    r[15] = 0xc006b5d4u;
    CHECK(!m->pre_step_hook(m->pre_step_ctx) && r[15] == 0xc006b5d4u &&
          vm_guest_shutdown_step(&s, 32002) == VM_SHUTDOWN_UNAVAILABLE &&
          m->pre_step_hook == other_hook, "changed interrupt code accepted");
    vm_guest_shutdown_detach(&s);
}

int main(void) {
    s5l8900_t *m = calloc(1, sizeof *m);
    if (!m || !s5l8900_init(m, S5L_BRINGUP_PHYS_BASE, S5L_BRINGUP_RAM_SIZE))
        return 1;
    test_boundaries(m);
    const char *path = getenv("S5LBOX_TEST_POWER_KERNEL");
    if (path && *path) test_private_board(m, path);
    else puts("SKIP: exact power switch requires S5LBOX_TEST_POWER_KERNEL");
    s5l8900_free(m);
    free(m);
    printf("guest shutdown: %u checks, %u failures\n", checks, failures);
    return failures ? 1 : 0;
}
