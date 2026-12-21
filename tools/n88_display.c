/*
 * S5LBox - original N88 iBoot DSIM initialization for host kernel entry.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_display.h"

#include <stdlib.h>

#define IMAGE UINT32_C(0x4ff00000)
#define PANEL_TABLE (IMAGE + 0x2b244u)
#define READY (IMAGE + 0x2d3d0u)
#define GATE (S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_DSIM_GATE)
#define STACK UINT32_C(0x42018000)
#define RESUME UINT32_C(0x42000100)

typedef struct {
    s5l8920_t *board;
    const uint8_t *image;
    uint32_t stack[96 + 7], lanes[2];
    bool saved[96 + 7], programmed[2];
    uint64_t ticks;
    unsigned writes, delays;
    bool refused, ready;
} display_call_t;

static bool within(uint32_t address, uint32_t start, unsigned size, unsigned n) {
    return address >= start && (uint64_t)address + n <= (uint64_t)start + size;
}

static bool code(uint32_t address, unsigned n) {
    /* Controller body, gate helper, delay, counter, conversion and divide. */
    static const struct { uint32_t start, size; } ranges[] = {
        {0x95b4, 0x234}, {0x13f1c, 0x2a}, {0x14ec0, 0x46},
        {0x4bd4, 0x26}, {0x4c08, 4}, {0x23048, 14}, {0x21d28, 0xf4}
    };
    for (size_t i = 0; i < sizeof ranges / sizeof ranges[0]; ++i)
        if (within(address, IMAGE + ranges[i].start, ranges[i].size, n)) return true;
    return false;
}

static bool failed(void *context) {
    display_call_t *c = context;
    return c->refused || arm_bus_access_failed(&c->board->bus);
}

static uint32_t little_endian(const uint8_t *p, unsigned n) {
    uint32_t value = 0;
    for (unsigned i = 0; i < n; ++i) value |= (uint32_t)p[i] << (8 * i);
    return value;
}

static uint32_t read_value(void *context, uint32_t address, unsigned n) {
    display_call_t *c = context;
    if (failed(c)) return 0;
    if (code(address, n) || within(address, PANEL_TABLE, 64, n) ||
        within(address, IMAGE + 0x97ec, 8, n)) {
        return little_endian(c->image + (address - IMAGE), n);
    }
    if (n == 4 && !(address & 3)) {
        if (within(address, STACK - 384, sizeof c->stack, n)) {
            unsigned index = (address - (STACK - 384)) / 4;
            if (c->saved[index]) return c->stack[index];
        } else if (within(address, READY + 4, sizeof c->lanes, n)) {
            unsigned index = (address - READY - 4) / 4;
            if (c->programmed[index]) return c->lanes[index];
        } else if (address == S5L8920_PMGR_BASE + S5L8920_TIMEBASE_LOW) {
            return (uint32_t)c->ticks;
        } else if (address == S5L8920_PMGR_BASE + S5L8920_TIMEBASE_HIGH) {
            return (uint32_t)(c->ticks >> 32);
        } else if (address == GATE || within(address, S5L8920_DSIM_BASE, 0x80, n)) {
            return c->board->bus.read32(c->board->bus.ctx, address);
        }
    }
    c->refused = true;
    return 0;
}

static void write_value(void *context, uint32_t address, unsigned n, uint32_t value) {
    display_call_t *c = context;
    if (failed(c)) return;
    if (n == 1 && address == READY) {
        c->ready = value == 1;
        return;
    }
    if (n == 4 && !(address & 3)) {
        if (within(address, STACK - 384, 384, n)) {
            unsigned index = (address - (STACK - 384)) / 4;
            c->stack[index] = value;
            c->saved[index] = true;
            return;
        }
        if (within(address, READY + 4, sizeof c->lanes, n)) {
            unsigned index = (address - READY - 4) / 4;
            c->lanes[index] = value;
            c->programmed[index] = true;
            return;
        }
        if (address == GATE || within(address, S5L8920_DSIM_BASE, 0x80, n)) {
            c->board->bus.write32(c->board->bus.ctx, address, value);
            if (address != GATE && !failed(c)) ++c->writes;
            return;
        }
    }
    c->refused = true;
}

#define DISPLAY_ACCESS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t address) { \
    return (uint##bits##_t)read_value(ctx, address, (bits)/8u); \
} \
static void write##bits(void *ctx, uint32_t address, uint##bits##_t value) { \
    write_value(ctx, address, (bits)/8u, value); \
}
DISPLAY_ACCESS(8)
DISPLAY_ACCESS(16)
DISPLAY_ACCESS(32)

static bool initialize(display_call_t *c, arm_cpu_t *cpu, const arm_bus_t *bus,
                       const arm_a8_config_t *config) {
    if (!arm_reset_cortex_a8(cpu, bus, config)) return false;
    /* Prepared state immediately after the logging call. The push pair
     * in the prologue saved r8, r10, r4-r7 and lr in increasing order. */
    static const unsigned saved[] = {8, 10, 4, 5, 6, 7, 14};
    for (unsigned i = 0; i < 7; ++i) {
        c->stack[96 + i] = saved[i] == 14 ? RESUME | 1u : 0x12340000u + saved[i];
        c->saved[96 + i] = true;
    }
    cpu->cpsr = ARM_MODE_SVC | ARM_CPSR_I | ARM_CPSR_F | ARM_CPSR_T;
    cpu->r[4] = PANEL_TABLE;
    cpu->r[7] = STACK + 20;
    cpu->r[13] = STACK;
    cpu->r[14] = IMAGE + 0x95b5;
    cpu->r[15] = IMAGE + 0x95b4;
    while (cpu->r[15] != RESUME) {
        if (c->ticks >= 500000 || !code(cpu->r[15], 2)) return false;
        if (cpu->r[15] == IMAGE + 0x14ec0) ++c->delays;
        if (arm_step(cpu) != ARM_OK || failed(c)) return false;
        /* Independent setup epoch. Supply one tick in each domain per
         * instruction and leave the kernel timebase at its own origin. */
        ++c->ticks;
        if (!s5l8920_dsim_board_system_clock(c->board, 1) ||
            !s5l8920_dsim_board_phy_clock(c->board, 1)) return false;
    }
    for (unsigned i = 0; i < 6; ++i)
        if (cpu->r[saved[i]] != c->stack[96 + i]) return false;
    return !cpu->r[0] && cpu->r[13] == STACK + 28 && c->ready && c->delays == 2;
}

bool n88_display_readback(s5l8920_dsim_t *controller, const n88_dsim_inputs_t *inputs) {
    if (!controller || !inputs) return false;
    const uint8_t *p = inputs->bytes;
    uint32_t timer = little_endian(p + 4, 4);
    if (timer > S5L8920_DSIM_TIMER_REMAINING) return false;
    s5l8920_dsim_readback_input_t r = {
        .known = little_endian(p, 4),
        .timer = (s5l8920_dsim_timer_readback_t)timer
    };
    for (unsigned i = 0; i < 32; ++i) r.word[i] = little_endian(p + 8 + i * 4, 4);
    return s5l8920_dsim_configure_readback(controller, &r);
}

bool n88_display_init(n88_display_t *display, s5l8920_t *board,
                      const uint8_t *iboot, const arm_a8_config_t *config,
                      const n88_dsim_inputs_t *inputs) {
    if (!display || !board || !board->ram || board->dsim || board->timebase_ticks ||
        !board->clock_gate[S5L8920_DSIM_GATE].configured || !iboot || !config) return false;
    /* Explicit idle/reset and settling assumptions for this experiment.
     * No initial values for unknown passive words are supplied here. */
    const s5l8920_dsim_input_t input = {
        {24000000, 0x0010010f, 0xffff, 0, UINT32_MAX}, 3, 2, 5, 7, 24000
    };
    if (!s5l8920_dsim_configure(&display->controller, &input) ||
        (inputs && !n88_display_readback(&display->controller, inputs)) ||
        !s5l8920_dsim_attach(board, &display->controller)) return false;
    display_call_t call = {.board = board, .image = iboot};
    arm_bus_t bus = {
        .ctx = &call, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .access_failed = failed
    };
    arm_cpu_t *cpu = calloc(1, sizeof *cpu);
    if (!cpu) return false;
    bool complete = initialize(&call, cpu, &bus, config);
    free(cpu);
    if (!complete) return false;
    display->steps = (unsigned)call.ticks;
    display->delays = call.delays;
    display->writes = call.writes;
    return true;
}
