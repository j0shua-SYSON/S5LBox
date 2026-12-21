/*
 * S5LBox - N88 low-level bootloader clock setup for the host handoff.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_clock.h"

#include <stdlib.h>
#include <string.h>

#define IMAGE UINT32_C(0x84000000)
#define CLOCK_STATE UINT32_C(0x84013f50)
#define STACK UINT32_C(0x40010000)

typedef struct {
    s5l8920_t *board;
    const uint8_t *image;
    uint8_t state[0x8c];
    uint8_t stack[1024];
    bool refused, audio;
    unsigned audio_writes;
    unsigned gate_writes, selector_writes, pll_writes, pll_reads, refresh_writes;
} clock_call_t;

static bool within(uint32_t address, unsigned n, uint32_t start, size_t count) {
    return address >= start && (uint64_t)address + n <= (uint64_t)start + count;
}

static uint8_t *writable(clock_call_t *c, uint32_t address, unsigned n) {
    if (within(address, n, CLOCK_STATE, sizeof c->state))
        return c->state + (address - CLOCK_STATE);
    if (within(address, n, STACK, sizeof c->stack))
        return c->stack + (address - STACK);
    return NULL;
}

static bool failed(void *context) {
    clock_call_t *c = context;
    return c->refused || arm_bus_access_failed(&c->board->bus);
}

static uint32_t read_value(void *context, uint32_t address, unsigned n) {
    clock_call_t *c = context;
    if (failed(c)) return 0;
    if (c->audio && !within(address, n, IMAGE + 0x9888, 0x4a)) {
        c->refused = true;
        return 0;
    }
    const uint8_t *p = writable(c, address, n);
    if (!p && within(address, n, IMAGE, N88_LLB_SIZE)) p = c->image + (address - IMAGE);
    if (p) {
        uint32_t value = 0;
        for (unsigned i = 0; i < n; ++i) value |= (uint32_t)p[i] << (8 * i);
        return value;
    }
    if (n == 4 && !(address & 3)) {
        bool pll = within(address, n, S5L8920_PLL_BASE, 4 * S5L8920_PLL_COUNT);
        if (pll || within(address, n, S5L8920_CLOCK_GATE_BASE, 4 * S5L8920_CLOCK_GATE_COUNT)) {
            if (pll) ++c->pll_reads;
            return c->board->bus.read32(c->board->bus.ctx, address);
        }
    }
    c->refused = true;
    return 0;
}

static void write_value(void *context, uint32_t address, unsigned n, uint32_t value) {
    clock_call_t *c = context;
    if (failed(c)) return;
    if (c->audio) {
        if (n != 4 || (address & 3) ||
            (address != S5L8920_AUDIO_NCO_BASE && address != S5L8920_AUDIO_AHB_REQUEST &&
             !within(address, n, S5L8920_AUDIO_APB_BASE, 16))) {
            c->refused = true;
            return;
        }
        c->board->bus.write32(c->board->bus.ctx, address, value);
        if (!failed(c)) ++c->audio_writes;
        return;
    }
    uint8_t *p = writable(c, address, n);
    if (p) {
        for (unsigned i = 0; i < n; ++i) p[i] = (uint8_t)(value >> (8 * i));
        return;
    }
    if (n != 4 || (address & 3)) {
        c->refused = true;
        return;
    }
    if (within(address, n, S5L8920_PLL_BASE, 4 * S5L8920_PLL_COUNT)) ++c->pll_writes;
    else if (within(address, n, S5L8920_CLOCK_GATE_BASE, 4 * S5L8920_CLOCK_GATE_COUNT))
        ++c->gate_writes;
    else if (within(address, n, S5L8920_CLOCK_SELECT_BASE, 4 * S5L8920_CLOCK_SELECT_COUNT))
        ++c->selector_writes;
    else if (address == S5L8920_DMC_BASE + 0x10) ++c->refresh_writes;
    else {
        c->refused = true;
        return;
    }
    c->board->bus.write32(c->board->bus.ctx, address, value);
}

#define CLOCK_ACCESS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t address) { \
    return (uint##bits##_t)read_value(ctx, address, (bits)/8u); \
} \
static void write##bits(void *ctx, uint32_t address, uint##bits##_t value) { \
    write_value(ctx, address, (bits)/8u, value); \
}
CLOCK_ACCESS(8)
CLOCK_ACCESS(16)
CLOCK_ACCESS(32)

/* These are two independent calls on the same board and clock state.
 * The caller selects a 24 MHz reference with one tick per retired
 * instruction during setup. Timebase and kernel instruction counts start
 * at zero after the handoff. */
static bool invoke(clock_call_t *call, arm_cpu_t *cpu, const arm_bus_t *bus,
                   const arm_a8_config_t *config, uint32_t entry, uint32_t resume,
                   uint32_t expected, unsigned *steps) {
    if (!arm_reset_cortex_a8(cpu, bus, config)) return false;
    cpu->cpsr = ARM_MODE_SVC | ARM_CPSR_I | ARM_CPSR_F | ARM_CPSR_T;
    cpu->r[0] = 0;
    cpu->r[13] = STACK + sizeof call->stack;
    cpu->r[14] = resume | 1u;
    cpu->r[15] = entry;
    *steps = 0;
    while (cpu->r[15] != resume) {
        if (*steps >= 100000 || arm_step(cpu) != ARM_OK || failed(call)) return false;
        ++*steps;
        for (unsigned i = 0; i < S5L8920_PLL_COUNT; ++i)
            if (!s5l8920_pll_reference_clock(call->board, i, 1)) return false;
    }
    return cpu->r[0] == expected && cpu->r[13] == STACK + sizeof call->stack;
}

bool n88_llb_clock_init(s5l8920_t *board, const uint8_t *image,
                        const arm_a8_config_t *config, n88_clock_report_t *report) {
    if (!board || !board->ram || !image || !config || !report) return false;
    clock_call_t call = {.board = board, .image = image};
    arm_bus_t bus = {
        .ctx = &call, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .access_failed = failed
    };
    /* Explicit empty initial gate words and disabled PLLs. The caller
     * discards the fresh board on any incomplete setup. */
    for (unsigned i = 0; i < S5L8920_CLOCK_GATE_COUNT; ++i)
        if (!s5l8920_clock_gate_configure(board, i, 0)) return false;
    for (unsigned i = 0; i < S5L8920_PLL_COUNT; ++i)
        if (!s5l8920_pll_configure(board, i, 0, 24000000, 32)) return false;

    arm_cpu_t *cpu = calloc(1, sizeof *cpu);
    if (!cpu) return false;
    /* The two return addresses and mode-zero argument follow the direct
     * calls at 0x8400818c and 0x8400821c. Changing from mode 2 to 0
     * recalculates refresh before changing selector 15. */
    unsigned setup_steps = 0, mode_steps = 0;
    bool complete = invoke(&call, cpu, &bus, config, IMAGE + 0x86a8, IMAGE + 0x8190, 0,
                            &setup_steps) &&
        call.gate_writes == S5L8920_CLOCK_GATE_COUNT &&
        call.selector_writes == 2 * S5L8920_CLOCK_SELECT_COUNT &&
        call.pll_writes == 2 * S5L8920_PLL_COUNT && !call.refresh_writes &&
        invoke(&call, cpu, &bus, config, IMAGE + 0x897c, IMAGE + 0x8220, 2, &mode_steps) &&
        call.selector_writes == 2 * S5L8920_CLOCK_SELECT_COUNT + 1 &&
        call.refresh_writes == 1;
    free(cpu);
    if (!complete) return false;
    report->steps = setup_steps;
    report->mode_steps = mode_steps;
    report->pll_reads = call.pll_reads;
    for (unsigned i = 0; i < 28; ++i)
        report->hz[i] = read_value(&call, CLOCK_STATE + 0x1c + 4 * i, 4);
    return !failed(&call);
}

bool n88_llb_audio_init(s5l8920_t *board, const uint8_t *image,
                        const arm_a8_config_t *config, unsigned *steps) {
    if (!board || !board->ram || !image || !config || !steps ||
        board->audio_routing.channels != 3 || board->audio_routing.requested ||
        board->audio_nco.programmed) return false;
    clock_call_t call = {.board = board, .image = image, .audio = true};
    arm_bus_t bus = {
        .ctx = &call, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .access_failed = failed
    };
    arm_cpu_t *cpu = calloc(1, sizeof *cpu);
    if (!cpu) return false;
    /* Direct call from 0x84008174. This leaf writes NCO control, the
     * shared channel request and all four route slots, then returns. */
    unsigned count = 0;
    bool done = invoke(&call, cpu, &bus, config, IMAGE + 0x9888, IMAGE + 0x8178, 0, &count);
    free(cpu);
    if (!done || call.audio_writes != 6 || board->audio_routing.programmed != 15 ||
        board->audio_routing.requested != 7 || board->audio_nco.programmed != 1 ||
        board->audio_nco.control) return false;
    for (unsigned slot = 0; slot < 3; ++slot) {
        s5l8920_audio_route_t r;
        if (!s5l8920_audio_requested_route(board, slot, &r) || r.source != 2 * slot + 1 ||
            r.fifo_address != 0x84500000u + slot * 0x1004u) return false;
    }
    *steps = count;
    return true;
}
