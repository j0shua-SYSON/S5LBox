/*
 * S5LBox - N88 kernel handoff and missing-data tests.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_handoff.h"
#include <stdio.h>
#include <string.h>

#define CHECK(x) do { if (!(x)) { \
    fprintf(stderr, "line %d failed %s\n", __LINE__, #x); return 1; \
} } while (0)

static n88_handoff_t guest;
static uint8_t tree[4096];
static uint32_t used, model, bus_hz, seed_at, unknown, debug, cpu_id, vram, cells_at, pwm, pmu;

static void word(uint32_t v) {
    for (unsigned i = 0; i < 4; ++i) tree[used++] = (uint8_t)(v >> (8 * i));
}

static uint32_t property(const char *name, const char *v, uint32_t size) {
    memcpy(tree + used, name, strlen(name));
    used += 32;
    word(size);
    uint32_t off = used;
    if (v) memcpy(tree + used, v, size);
    used += (size + 3) & ~3u;
    return off;
}

static void node(const char *name, uint32_t properties, uint32_t children) {
    word(properties + 1);
    word(children);
    property("name", name, (uint32_t)strlen(name) + 1);
}

static void build(void) {
    static const char compatible[] = "N88AP\0iPhone2,1\0AppleARM";
    memset(tree, 0, sizeof tree);
    used = 0;
    node("device-tree", 2, 6);
    model = property("model", "iPhone2,1", 10);
    property("compatible", compatible, sizeof compatible);
    node("chosen", 4, 0);
    seed_at = property("random-seed", NULL, 2);
    property("firmware-version", NULL, 256);
    debug = property("debug-enabled", NULL, 4);
    unknown = property("unavailable", NULL, 5);
    node("cpus", 2, 1);
    cells_at = property("#address-cells", "\1\0\0", 4);
    property("#size-cells", NULL, 4);
    node("cpu0", 7, 0);
    cpu_id = property("reg", NULL, 4);
    property("timebase-frequency", NULL, 4);
    property("fixed-frequency", NULL, 4);
    bus_hz = property("bus-frequency", NULL, 4);
    property("peripheral-frequency", NULL, 4);
    property("memory-frequency", NULL, 4);
    property("clock-frequency", NULL, 4);
    node("pram", 1, 0);
    property("reg", NULL, 8);
    node("memory", 1, 0);
    property("reg", NULL, 8);
    node("vram", 1, 0);
    vram = property("reg", NULL, 8);
    node("arm-io", 0, 4);
    node("vic", 1, 0);
    property("#address-cells", NULL, 4);
    node("gpio", 1, 0);
    property("#address-cells", NULL, 4);
    node("i2c0", 0, 1);
    node("pmu", 1, 0);
    pmu = property("#address-cells", NULL, 4);
    node("pwm", 0, 1);
    node("vibrator", 1, 0);
    pwm = property("reg", NULL, 4);
}

static int test_unavailable(bool alias) {
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    arm_cpu_t *cpu = &guest.board.cpu;
    const arm_bus_t *bus = cpu->bus;
    uint32_t tree_address = N88_TREE_PA - (alias ? S5L8920_RAM_BASE : 0);
    CHECK(!bus->host_ram(bus->ctx, tree_address + seed_at, 2));
    CHECK(!bus->host_ram(bus->ctx, tree_address - 1, 2));
    CHECK(!arm_bus_access_failed(bus));
    /* LDRB r2,[r1] must be rejected through both RAM windows, including
     * after a valid read in the same data-cache block. */
    bus->write32(bus->ctx, S5L8920_RAM_BASE, 0xe5d12000u);
    cpu->r[15] = S5L8920_RAM_BASE;
    cpu->r[1] = tree_address + seed_at - 4;
    CHECK(arm_step(cpu) == ARM_OK && cpu->r[2] == 2 && cpu->cycles == 1);
    cpu->r[15] = S5L8920_RAM_BASE;
    cpu->r[1] = tree_address + seed_at;
    cpu->r[2] = 0x12345678u;
    uint32_t cpsr = cpu->cpsr;
    CHECK(arm_step(cpu) == ARM_HALT && cpu->cycles == 1 && cpu->r[15] == S5L8920_RAM_BASE);
    CHECK(cpu->cpsr == cpsr && cpu->r[2] == 0x12345678u);
    CHECK(guest.blocked_address == N88_TREE_PA + seed_at && arm_bus_access_failed(bus));
    CHECK(guest.board.bus_failure.reason == S5L8920_BUS_OK);
    bus->write32(bus->ctx, S5L8920_RAM_BASE, 0);
    CHECK(guest.board.ram[3] == 0xe5);
    CHECK(!n88_handoff_init(&guest, tree, used, NULL));
    n88_handoff_free(&guest);
    CHECK(!guest.board.ram && !guest.blocked_address && !guest.bus.ctx);
    return 0;
}

int main(void) {
    build();
    CHECK(!n88_handoff_init(NULL, tree, used, NULL));
    CHECK(!n88_handoff_init(&guest, NULL, used, NULL));
    CHECK(!n88_handoff_init(&guest, tree, N88_TREE_CAPACITY + 1, NULL));
    CHECK(!n88_handoff_init(&guest, tree, used - 1, NULL));
    tree[model + 6] = '1';
    CHECK(!n88_handoff_init(&guest, tree, used, NULL));
    tree[model + 6] = '2';
    tree[cells_at] = 2;
    CHECK(!n88_handoff_init(&guest, tree, used, NULL));
    tree[cells_at] = 1;
    tree[cpu_id] = 1;
    CHECK(!n88_handoff_init(&guest, tree, used, NULL));
    tree[cpu_id] = 0;
    tree[bus_hz] = 1;
    CHECK(!n88_handoff_init(&guest, tree, used, NULL));
    tree[bus_hz] = 0;
    CHECK(!guest.board.ram && !guest.bus.ctx);
    CHECK(!test_unavailable(false) && !test_unavailable(true));

    uint16_t seed = 0xa5c3;
    CHECK(n88_handoff_init(&guest, tree, used, &seed));
    const arm_bus_t *b = guest.board.cpu.bus;
    CHECK(guest.board.cpu.arch == ARM_ARCH_V7_CORTEX_A8);
    CHECK(guest.board.cpu.r[0] == N88_ARGS_PA && guest.board.cpu.a8_config.revision == ARM_A8_R3P2);
    CHECK(b->read32(b->ctx, N88_ARGS_PA) == 0x00050001);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x0c) == N88_VIDEO_PA - S5L8920_RAM_BASE);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x10) == 0x41110000);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x14) == N88_VIDEO_PA);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x30) == 0x81100000);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x34) == used);
    CHECK(b->read32(b->ctx, N88_ARGS_PA + 0x38) == ' ');
    CHECK(b->read32(b->ctx, N88_TREE_PA + bus_hz) == 100000000);
    CHECK(b->read32(b->ctx, N88_TREE_PA + cpu_id) == 0);
    CHECK(b->read32(b->ctx, N88_TREE_PA + pmu) == 0);
    CHECK(b->read32(b->ctx, N88_TREE_PA + pwm) == 0);
    CHECK(b->read32(b->ctx, N88_TREE_PA + vram) == N88_VIDEO_PA);
    CHECK(b->read32(b->ctx, N88_TREE_PA + vram + 4) == 0x1c2000);
    CHECK(!tree[vram + 2]);
    CHECK(b->read32(b->ctx, N88_TREE_PA + debug) == 0);
    CHECK(b->read16(b->ctx, N88_TREE_PA + seed_at) == seed);
    CHECK(!tree[bus_hz] && !tree[seed_at] && !arm_bus_access_failed(b));
    CHECK(!b->host_ram(b->ctx, N88_ARGS_PA - 1, 2) && b->host_ram(b->ctx, S5L8920_RAM_BASE, 4));
    b->read32(b->ctx, N88_TREE_PA + unknown - 2);
    CHECK(guest.blocked_address == N88_TREE_PA + unknown && arm_bus_access_failed(b));
    n88_handoff_free(&guest);

    uint32_t forbidden[] = {0x2c, 0x138};
    for (unsigned i = 0; i < 2; ++i) {
        CHECK(n88_handoff_init(&guest, tree, used, NULL));
        b->read8(b->ctx, N88_ARGS_PA + forbidden[i] - S5L8920_RAM_BASE);
        CHECK(guest.blocked_address == N88_ARGS_PA + forbidden[i]);
        n88_handoff_free(&guest);
    }
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    b->read32(b->ctx, 0xf0000000u);
    CHECK(!guest.blocked_address && arm_bus_access_failed(b));
    CHECK(guest.board.bus_failure.address == 0xf0000000u);
    n88_handoff_free(&guest);
    puts("N88 handoff checks passed");
    return 0;
}
