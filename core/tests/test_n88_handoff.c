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
static uint8_t tree[16384];
static uint32_t serial, behavior, proxy, die_at, soc_at, unique_at, vcores;
static uint32_t chip, io_rates, usb_hz, audio_hz, vic_off, calibration, product_id;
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
    node("device-tree", 3, 8);
    model = property("model", "iPhone2,1", 10);
    property("compatible", compatible, sizeof compatible);
    serial = property("serial-number", NULL, 32);
    node("chosen", 9, 0);
    die_at = property("die-id", NULL, 8);
    soc_at = property("chip-id", NULL, 4);
    unique_at = property("unique-chip-id", NULL, 8);
    proxy = property("nvram-proxy-data", NULL, S5L8920_NVRAM_PROXY_SIZE);
    behavior = property("software-behavior", NULL, 16);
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
    node("backlight", 1, 0);
    calibration = property("display-backlight-calibration", NULL, 4);
    node("product", 1, 0);
    product_id = property("product-id", NULL, N88_PRODUCT_ID_SIZE);
    node("arm-io", 3, 5);
    chip = property("chip-revision", NULL, 4);
    io_rates = property("clock-frequencies", NULL, 128);
    usb_hz = property("usbphy-frequency", NULL, 4);
    node("audio-complex", 1, 0);
    audio_hz = property("ncoref-frequency", NULL, 4);
    node("vic", 2, 0);
    vic_off = property("vic-offset", NULL, 4);
    property("#address-cells", NULL, 4);
    node("gpio", 1, 0);
    property("#address-cells", NULL, 4);
    node("i2c0", 0, 1);
    node("pmu", 2, 0);
    vcores = property("swi-vcores", NULL, 12);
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

static int test_empty_config(void) {
    const uint32_t offsets[] = {serial, behavior, proxy};
    const uint32_t sizes[] = {32, 16, S5L8920_NVRAM_PROXY_SIZE};
    const n88_options_t empty = {.empty_config = true};
    const n88_options_t defaults = {0};
    for (size_t i = 0; i < sizeof offsets / sizeof offsets[0]; ++i) {
        uint32_t off = offsets[i];
        CHECK(n88_handoff_init(&guest, tree, used, &defaults));
        const arm_bus_t *b = guest.board.cpu.bus;
        b->read8(b->ctx, N88_TREE_PA + off);
        CHECK(guest.blocked_address == N88_TREE_PA + off);
        n88_handoff_free(&guest);

        /* Reject a missing name, short value with unchanged alignment, or
         * occupied final byte. No partially prepared tree may survive. */
        tree[off - 36] ^= 1;
        CHECK(!n88_handoff_init(&guest, tree, used, &empty));
        tree[off - 36] ^= 1;
        tree[off - 4] = (uint8_t)(sizes[i] - 1u);
        tree[off - 3] = (uint8_t)((sizes[i] - 1u) >> 8);
        CHECK(!n88_handoff_init(&guest, tree, used, &empty));
        tree[off - 4] = (uint8_t)sizes[i];
        tree[off - 3] = (uint8_t)(sizes[i] >> 8);
        tree[off + sizes[i] - 1] = 1;
        CHECK(!n88_handoff_init(&guest, tree, used, &empty));
        tree[off + sizes[i] - 1] = 0;
        CHECK(!guest.board.ram && !guest.bus.ctx && !guest.blocked_address);
    }
    uint8_t bank[S5L8920_NVRAM_PROXY_SIZE];
    CHECK(s5l8920_build_empty_nvram_proxy(bank, sizeof bank));
    CHECK(n88_handoff_init(&guest, tree, used, &empty));
    const arm_bus_t *b = guest.board.cpu.bus;
    for (size_t i = 0; i < sizeof offsets / sizeof offsets[0]; ++i) {
        for (uint32_t j = 0; j < sizes[i]; ++j) {
            uint32_t off = offsets[i] + j;
            CHECK(!tree[off]);
            CHECK(b->read8(b->ctx, N88_TREE_PA + off) == (offsets[i] == proxy ? bank[j] : 0));
        }
    }
    CHECK(!arm_bus_access_failed(b));
    b->read8(b->ctx, N88_TREE_PA + seed_at);
    CHECK(guest.blocked_address == N88_TREE_PA + seed_at);
    n88_handoff_free(&guest);
    return 0;
}

static int test_platform(void) {
    n88_options_t b5 = {.chip_b5 = true};
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    const arm_bus_t *b = guest.board.cpu.bus;
    b->read32(b->ctx, N88_TREE_PA + chip);
    CHECK(guest.blocked_address == N88_TREE_PA + chip);
    n88_handoff_free(&guest);

    tree[io_rates - 4] = 127;
    CHECK(!n88_handoff_init(&guest, tree, used, &b5));
    tree[io_rates - 4] = 128;
    uint32_t occupied[] = {io_rates + 127, chip, usb_hz, audio_hz, vic_off};
    for (size_t i = 0; i < sizeof occupied / sizeof occupied[0]; ++i) {
        tree[occupied[i]] = 1;
        CHECK(!n88_handoff_init(&guest, tree, used, &b5));
        tree[occupied[i]] = 0;
        CHECK(!guest.board.ram && !guest.bus.ctx);
    }
    CHECK(n88_handoff_init(&guest, tree, used, &b5));
    static const uint32_t expected_khz[] = {
        150000, 100000, 100000, 81000, 100000, 100000, 54000, 200000,
        150000, 100000, 50, 0, 150000, 0, 40500, 600000,
        1000, 1000, 1000, 24000, 40500, 0, 10800, 54000,
        162000, 200000, 24000, 24000
    };
    for (unsigned i = 0; i < 28; ++i)
        CHECK(b->read32(b->ctx, N88_TREE_PA + io_rates + i * 4) == expected_khz[i] * 1000u);
    CHECK(b->read32(b->ctx, N88_TREE_PA + chip) == 0x15);
    CHECK(b->read32(b->ctx, N88_TREE_PA + usb_hz) == 24000000);
    CHECK(b->read32(b->ctx, N88_TREE_PA + audio_hz) == 162000000);
    CHECK(b->read32(b->ctx, N88_TREE_PA + vic_off) == 0);
    CHECK(!tree[chip] && !tree[io_rates] && !arm_bus_access_failed(b));
    for (unsigned i = 112; i < 128; ++i) CHECK(guest.unprepared[io_rates + i]);
    b->read32(b->ctx, N88_TREE_PA - S5L8920_RAM_BASE + io_rates + 110);
    CHECK(guest.blocked_address == N88_TREE_PA + io_rates + 112);
    n88_handoff_free(&guest);
    return 0;
}

static int test_product(void) {
    n88_options_t options = {.has_product_id = true};
    for (unsigned i = 0; i < N88_PRODUCT_ID_SIZE; ++i)
        options.product_id[i] = (uint8_t)(0x40 + i);
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    const arm_bus_t *b = guest.board.cpu.bus;
    memset(options.product_id, 0, sizeof options.product_id);
    for (unsigned i = 0; i < N88_PRODUCT_ID_SIZE; ++i) {
        CHECK(!tree[product_id + i]);
        CHECK(b->read8(b->ctx, N88_TREE_PA + product_id + i) == 0x40 + i);
    }
    b->read32(b->ctx, N88_TREE_PA + calibration);
    CHECK(guest.blocked_address == N88_TREE_PA + calibration);
    n88_handoff_free(&guest);
    options = (n88_options_t){.zero_backlight = true};
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(!b->read32(b->ctx, N88_TREE_PA + calibration) && !arm_bus_access_failed(b));
    b->read8(b->ctx, N88_TREE_PA + product_id);
    CHECK(guest.blocked_address == N88_TREE_PA + product_id);
    n88_handoff_free(&guest);
    tree[calibration] = 4;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    tree[calibration] = 0;
    options.has_product_id = true;
    options.product_id[0] = 1;
    tree[product_id - 4] = N88_PRODUCT_ID_SIZE - 1;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    tree[product_id - 4] = N88_PRODUCT_ID_SIZE;
    tree[product_id + N88_PRODUCT_ID_SIZE - 1] = 1;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    tree[product_id + N88_PRODUCT_ID_SIZE - 1] = 0;
    CHECK(!guest.board.ram && !guest.bus.ctx);
    return 0;
}

static void pin(n88_gpio_t *gpio, unsigned index, uint16_t word, uint8_t level) {
    gpio->controls[2 * index] = (uint8_t)word;
    gpio->controls[2 * index + 1] = (uint8_t)(word >> 8);
    gpio->levels[index] = level;
}

static int test_gpio(void) {
    n88_gpio_t gpio;
    n88_options_t options = {.gpio = &gpio};
    const unsigned last = S5L8920_GPIO_PIN_COUNT - 1;
    const uint32_t base = S5L8920_GPIO_BASE;
    for (unsigned i = 0; i <= last; ++i) pin(&gpio, i, 0xd1e, 0xff);
    pin(&gpio, 0, 0xd1e, 1);    /* Disabled sampler, supplied readback */
    pin(&gpio, 1, 0x231, 0);    /* Peripheral pin with a low sample */
    pin(&gpio, 2, 0x213, 0xff); /* Enabled ordinary output */
    pin(&gpio, last, 0x210, 1);
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    const arm_bus_t *b = guest.board.cpu.bus;
    pin(&gpio, last, 0x210, 0);
    CHECK(b->read32(b->ctx, base) == 0xd1f);
    CHECK(b->read32(b->ctx, base + 4) == 0x230);
    CHECK(b->read32(b->ctx, base + 8) == 0x213);
    CHECK(b->read32(b->ctx, base + 4 * last) == 0x211);
    CHECK(!arm_bus_access_failed(b) && !guest.board.gpio_irq);
    CHECK(!guest.board.gpio[0].input_valid && guest.board.gpio[0].inactive_valid);
    CHECK(guest.board.gpio[1].input_valid && !guest.board.gpio[2].input_valid);
    b->write32(b->ctx, base, 0xd1e);
    b->read32(b->ctx, base);
    CHECK(guest.board.bus_failure.address == base && !guest.blocked_address);
    n88_handoff_free(&guest);

    /* A missing level is a valid starting condition. Reads still fail. */
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    b->read32(b->ctx, base + 12);
    CHECK(guest.board.bus_failure.address == base + 12);
    n88_handoff_free(&guest);
    pin(&gpio, last, 0x210, 2);
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    pin(&gpio, last, 0xffff, 0xff);
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    pin(&gpio, last, 0x213, 0);
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.bus.ctx);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!guest.board.gpio[0].programmed && !guest.board.gpio[last].input_valid);
    n88_handoff_free(&guest);
    return 0;
}

static int test_dart(void) {
    n88_dart_inputs_t dart = {0};
    const n88_options_t options = {.dart = &dart};
    dart.bank[0][0] = 0x70;
    dart.bank[0][4] = 0xa5;
    dart.bank[0][8] = 0x7b;
    dart.bank[1][11] = 0xc0;
    dart.bank[1][13] = 0x80;
    dart.bank[1][76] = 0x12;
    dart.bank[1][79] = 0xc4;
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    memset(&dart, 0, sizeof dart);
    arm_bus_t *b = &guest.bus;
    uint32_t first = S5L8920_DART_BASE, second = first + S5L8920_DART_STRIDE;
    CHECK(b->read32(b->ctx, first) == 0xa5 && b->read32(b->ctx, first + 12) == 0x70);
    CHECK(b->read32(b->ctx, first + 8) == 0x7b && b->read32(b->ctx, second + 8) == 0xc0000000);
    b->write32(b->ctx, second + 8, 0xc0001f01);
    CHECK(!arm_bus_access_failed(b) && b->read32(b->ctx, second + 8) == 0xc4000012);
    CHECK(guest.board.dart[1].segment[15] == 0x1001 && !guest.board.dart[0].programmed);
    b->write32(b->ctx, first + 8, 0x1f01);
    b->read32(b->ctx, first + 8);
    CHECK(guest.board.bus_failure.reason == S5L8920_BUS_REGISTER_REFUSED);
    n88_handoff_free(&guest);
    const unsigned bad[] = {3, 14, 15, 16, 79};
    for (unsigned i = 0; i < sizeof bad / sizeof bad[0]; ++i) {
        dart.bank[1][bad[i]] = 0x80;
        CHECK(!n88_handoff_init(&guest, tree, used, &options));
        CHECK(!guest.board.ram && !guest.bus.ctx && !guest.board.dart[0].configured);
        dart.bank[1][bad[i]] = 0;
    }
    dart.bank[1][12] = 1;
    dart.bank[1][19] = 0x10;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.bus.ctx);
    return 0;
}

static int spi0_request(const uint8_t *tx, unsigned length) {
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_SPI_BASE;
    b->write32(b->ctx, base, 0);
    b->write32(b->ctx, base + 12, 0);
    b->write32(b->ctx, base + 4, 0x4038);
    b->write32(b->ctx, base + 0x30, 2);
    b->write32(b->ctx, base + 0x38, 0);
    b->write32(b->ctx, base, 13);
    b->write32(b->ctx, base + 0x4c, length);
    b->write32(b->ctx, base + 0x34, length);
    b->write32(b->ctx, base + 4, 0x2041b8);
    for (unsigned i = 0; i < length; ++i) b->write32(b->ctx, base + 0x10, tx[i]);
    b->write32(b->ctx, S5L8920_GPIO_BASE + 4 * 148, 0x212);
    CHECK(!arm_bus_access_failed(b) && guest.spi0_flash.selected);
    return 0;
}

static int test_spi0(void) {
    const uint32_t cs = S5L8920_GPIO_BASE + 4 * 148;
    const uint32_t gate = S5L8920_CLOCK_GATE_BASE + 4 * 9;
    const uint32_t source = S5L8920_CLOCK_SELECT_BASE + 4 * 19;
    const uint32_t base = S5L8920_SPI_BASE;
    CHECK(!n88_spi0_attach(NULL) && !n88_spi0_attach(&guest));
    CHECK(n88_handoff_tick(NULL) == N88_TICK_TIMEBASE);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    arm_bus_t *b = &guest.bus;
    s5l8920_t *m = &guest.board;
    CHECK(!m->spi_flash[0] && !n88_spi0_attach(&guest));
    b->write32(b->ctx, cs, 0x213);
    CHECK(!n88_spi0_attach(&guest) && !guest.spi0_flash.initialized);
    CHECK(s5l8920_clock_gate_configure(m, 9, 0));
    b->write32(b->ctx, cs, 0x212);
    CHECK(!n88_spi0_attach(&guest) && !m->spi_flash[0]);
    b->write32(b->ctx, cs, 0x213);
    CHECK(n88_spi0_attach(&guest) && !n88_spi0_attach(&guest));
    CHECK(!guest.spi0_flash.image && guest.spi0_flash.powerup_ns == 100000);
    for (unsigned i = 0; i < 2399; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(guest.spi0_flash.powerup_ns == 42);
    b->write32(b->ctx, cs, 0x212);
    CHECK(m->bus_failure.reason == S5L8920_BUS_REGISTER_REFUSED && !guest.spi0_flash.selected);
    s5l8920_clear_bus_failure(m);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && !guest.spi0_flash.powerup_ns);
    b->write32(b->ctx, S5L8920_VIC_BASE + 0x10, 1u << 29);
    const uint8_t id[] = {0x9f, 0xff, 0xff, 0xff}, expected[] = {0xff, 0xbf, 0x25, 0x8e};
    CHECK(!spi0_request(id, sizeof id));
    s5l8920_spi_t idle = m->spi[0];
    CHECK(n88_handoff_tick(&guest) == N88_TICK_SPI0 && m->timebase_ticks == 2401);
    b->write32(b->ctx, source, 0xf02);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_SPI0);
    b->write32(b->ctx, source, 0xf01);
    for (unsigned i = 0; i < 64; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(!guest.spi0_bytes && !memcmp(&idle, &m->spi[0], sizeof idle));
    b->write32(b->ctx, gate, 15);
    for (unsigned i = 0; i < 64; ++i) {
        CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
        CHECK(guest.spi0_bytes == (i + 1) / 16);
    }
    CHECK(m->cpu.irq_line && !m->cpu.fiq_line);
    for (unsigned i = 0; i < sizeof expected; ++i)
        CHECK(b->read32(b->ctx, base + 0x20) == expected[i]);
    b->write32(b->ctx, base + 8, S5L8920_SPI_EVENT_MASK);
    b->write32(b->ctx, cs, 0x213);
    CHECK(!guest.spi0_flash.selected && !m->cpu.irq_line);

    const uint8_t read[] = {3, 0, 0, 0, 0xff};
    CHECK(!spi0_request(read, sizeof read));
    for (unsigned i = 0; i < 79; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    idle = m->spi[0];
    sst25vf080b_t peer = guest.spi0_flash;
    CHECK(n88_handoff_tick(&guest) == N88_TICK_SPI0 && guest.spi0_bytes == 8);
    CHECK(!memcmp(&idle, &m->spi[0], sizeof idle) && !memcmp(&peer, &guest.spi0_flash, sizeof peer));
    CHECK(!m->bus_failure.reason && !m->cpu.cycles);
    n88_handoff_free(&guest);
    CHECK(!guest.spi0_bytes && !guest.spi0_flash.initialized);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_TIMEBASE);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && m->timebase_ticks == 1);
    CHECK(!m->spi_flash[0] && !n88_spi0_attach(&guest));
    n88_handoff_free(&guest);
    return 0;
}

static int sensor_request(unsigned address, unsigned reg, int data) {
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_I2C_BASE;
    b->write32(b->ctx, base, address);
    b->write32(b->ctx, base + 8, 0xf0);
    b->write32(b->ctx, base + 0x10, reg);
    b->write32(b->ctx, base + 0x18, 1);
    if (data >= 0) b->write32(b->ctx, base + 0x20, (unsigned)data);
    b->write32(b->ctx, base + 0x24, data < 0 ? 4 : 5);
    CHECK(!arm_bus_access_failed(b) && guest.board.i2c[0].active);
    return 0;
}

static int wait_for_sensor(unsigned ticks, n88_tick_result_t result) {
    s5l8920_i2c_t *i = &guest.board.i2c[0];
    uint64_t start = guest.board.timebase_ticks;
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(guest.i2c0_sequence == i->sequence && guest.i2c0_remaining == ticks);
    for (unsigned t = 1; t < ticks; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(i->active && !i->status && guest.i2c0_remaining == 1);
    CHECK(n88_handoff_tick(&guest) == result);
    CHECK(!guest.i2c0_remaining && guest.board.timebase_ticks == start + ticks + 1);
    CHECK(!guest.board.cpu.cycles && !guest.board.bus_failure.reason);
    return 0;
}

static int test_sensors(void) {
    const n88_options_t options = {.sensors = true};
    const uint32_t base = S5L8920_I2C_BASE;
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!m->i2c[0].programmed && !guest.accelerometer.initialized && !guest.compass.initialized);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(m->i2c[0].programmed == 4 && !m->i2c[1].programmed && !m->i2c[2].programmed);
    CHECK(guest.accelerometer.initialized && guest.compass.initialized && !guest.compass.eeprom_known);
    b->write32(b->ctx, S5L8920_VIC_BASE + 0x10, 1u << S5L8920_I2C0_IRQ);
    CHECK(!sensor_request(0x1d, 0xf, -1) && !wait_for_sensor(2160, N88_TICK_OK));
    CHECK(!m->i2c[0].active && m->cpu.irq_line && !m->cpu.fiq_line);
    CHECK(b->read32(b->ctx, base + 12) == 0x10 && b->read32(b->ctx, base + 0x20) == 0x3b);
    b->write32(b->ctx, base + 12, 0x10);
    CHECK(!m->cpu.irq_line && guest.accel_transfers == 1);
    CHECK(!sensor_request(0x1f, 0xc0, -1) && !wait_for_sensor(540, N88_TICK_OK));
    CHECK(m->cpu.irq_line && b->read32(b->ctx, base + 12) == 0x20 && !m->i2c[0].rx_count);
    CHECK(guest.address_nacks == 1 && !guest.compass_transfers);
    b->write32(b->ctx, base + 12, 0x20);

    CHECK(!sensor_request(0x1e, 0xe0, 2) && !wait_for_sensor(1620, N88_TICK_OK));
    CHECK(guest.compass_transfers == 1 && guest.compass.eeprom_remaining == AK8973_EEPROM_START_NS);
    b->write32(b->ctx, base + 12, 0x10);
    for (unsigned t = 0; t < 7200; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(!guest.compass.eeprom_remaining);
    CHECK(!sensor_request(0x1e, 0x66, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
    CHECK(m->i2c[0].active && !m->i2c[0].status && !m->i2c[0].rx_count);
    CHECK(!m->cpu.irq_line && guest.compass_transfers == 1);
    n88_handoff_free(&guest);

    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(!sensor_request(0x74, 0, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
    CHECK(m->i2c[0].active && !m->i2c[0].status && !m->i2c[0].rx_count);
    CHECK(!guest.address_nacks && !guest.compass_transfers && !guest.accel_transfers);
    n88_handoff_free(&guest);
    return 0;
}

static int test_trim(void) {
    const uint8_t bytes[] = {0, 0x8a, 0xff};
    n88_options_t o = {.has_trim = true, .trim = {0, 0x8a, 0xff}};
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.sensors = true;
    o.has_trim = false;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.has_trim = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    memset(o.trim, 0, sizeof o.trim);
    CHECK(guest.compass.eeprom_known == 0x70 && !memcmp(guest.compass.eeprom + 4, bytes, 3));
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_I2C_BASE;
    for (unsigned t = 0; t < 2400; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(!sensor_request(0x1e, 0xe0, 2) && !wait_for_sensor(1620, N88_TICK_OK));
    b->write32(b->ctx, base + 12, 0x10);
    for (unsigned t = 0; t < 7200; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    for (unsigned i = 0; i < 3; ++i) {
        CHECK(!sensor_request(0x1e, 0x66 + i, -1) && !wait_for_sensor(2160, N88_TICK_OK));
        CHECK(b->read32(b->ctx, base + 12) == 0x10 && b->read32(b->ctx, base + 0x20) == bytes[i]);
        b->write32(b->ctx, base + 12, 0x10);
    }
    CHECK(guest.compass_transfers == 4 && !guest.address_nacks);
    CHECK(!sensor_request(0x1e, 0x65, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
    CHECK(guest.compass_transfers == 4 && !guest.board.i2c[0].rx_count);
    n88_handoff_free(&guest);
    return 0;
}

static int pmu_request(unsigned reg, unsigned len, uint32_t data) {
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_I2C_BASE;
    b->write32(b->ctx, base, 0x74);
    b->write32(b->ctx, base + 8, 0xf0);
    b->write32(b->ctx, base + 0x10, reg);
    b->write32(b->ctx, base + 0x18, len);
    for (unsigned i = 0; i < len; ++i)
        b->write32(b->ctx, base + 0x20, (data >> (8 * i)) & 0xff);
    b->write32(b->ctx, base + 0x24, 5);
    CHECK(!arm_bus_access_failed(b) && guest.board.i2c[0].active);
    return 0;
}

static int test_pmu_setup(void) {
    n88_options_t o = {.sensors = true, .pmu_setup = true};
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu0.mode = N88_PMU0_PENDING;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu0.mode = N88_PMU0_SAMPLE;
    for (unsigned enabled = 0; enabled < 2; ++enabled) {
        o.pmu_setup = enabled != 0;
        CHECK(n88_handoff_init(&guest, tree, used, &o));
        b->write32(b->ctx, S5L8920_VIC_BASE + 0x10, 1u << S5L8920_I2C0_IRQ);
        CHECK(!pmu_request(9, 4, 0xffffdfff));
        CHECK(!wait_for_sensor(3240, enabled ? N88_TICK_OK : N88_TICK_I2C0));
        if (enabled) {
            CHECK(m->pmu_events.masks_programmed == 15 && m->pmu_events.masks == 0xffffdfff);
            CHECK(m->cpu.irq_line && !m->i2c[0].active);
            b->write32(b->ctx, S5L8920_I2C_BASE + 12, 0x10);
            CHECK(!pmu_request(0x12, 2, 0x4000) && !wait_for_sensor(2160, N88_TICK_OK));
            CHECK(m->cpu.irq_line && m->pmu_config.suspend_programmed);
            CHECK(!m->pmu_config.suspend[0] && m->pmu_config.suspend[1] == 0x40);
            b->write32(b->ctx, S5L8920_I2C_BASE + 12, 0x10);
            CHECK(!pmu_request(0x12, 2, 0x4001) && !wait_for_sensor(2160, N88_TICK_I2C0));
            CHECK(!m->pmu_config.suspend[0] && m->pmu_config.suspend[1] == 0x40);
        } else {
            CHECK(!m->pmu_events.masks_programmed && !m->pmu_config.suspend_programmed);
        }
        CHECK(!m->cpu.irq_line && m->i2c[0].active && !m->i2c[0].status);
        CHECK(!m->pmu_events.configured && !m->pmu_events.status_valid && !m->pmu_events.pending);
        n88_handoff_free(&guest);
    }
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!sensor_request(0x74, 9, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
    CHECK(!m->pmu_events.masks_programmed && !m->i2c[0].rx_count);
    n88_handoff_free(&guest);
    return 0;
}

static int pmu_bytes(unsigned reg, const uint8_t *bytes, unsigned length, bool write,
                     n88_tick_result_t result) {
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_I2C_BASE;
    b->write32(b->ctx, base, 0x74);
    b->write32(b->ctx, base + 8, 0xf0);
    b->write32(b->ctx, base + 0x10, reg);
    b->write32(b->ctx, base + 0x18, length);
    if (write)
        for (unsigned j = 0; j < length; ++j) b->write32(b->ctx, base + 0x20, bytes[j]);
    b->write32(b->ctx, base + 0x24, write ? 5 : 4);
    CHECK(!arm_bus_access_failed(b) && guest.board.i2c[0].active);
    CHECK(!wait_for_sensor(540 * (length + (write ? 2 : 3)), result));
    if (result != N88_TICK_OK) {
        CHECK(guest.board.i2c[0].active && !guest.board.i2c[0].status && !guest.board.i2c[0].rx_count);
        return 0;
    }
    CHECK(!guest.board.i2c[0].active && b->read32(b->ctx, base + 12) == 0x10);
    if (!write)
        for (unsigned j = 0; j < length; ++j) CHECK(b->read32(b->ctx, base + 0x20) == bytes[j]);
    b->write32(b->ctx, base + 12, 0x10);
    return 0;
}

static int test_pmu_inputs(void) {
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}};
    n88_pmu_inputs_t *p = &o.pmu_inputs;
    const uint8_t status[] = {0x12, 0x34, 0x56, 0x78};
    const uint8_t a[] = {0x11, 0, 0x38, 0, 0xff, 1, 2, 3};
    const uint8_t b[] = {4, 3, 2, 1, 0, 0x55, 0xaa, 0xfe};
    p->has_status = true;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    p->has_status = false;
    p->status = 0x78563412;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    p->has_status = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(5, status, 4, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x50, a, 8, false, N88_TICK_I2C0));
    n88_handoff_free(&guest);
    memcpy(p->pins, a, 8);
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    p->has_pins = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    memset(p, 0, sizeof *p);
    CHECK(!pmu_bytes(0x50, a, 8, false, N88_TICK_OK) && !guest.board.pmu_config.pins_programmed);
    CHECK(!pmu_bytes(0x50, b, 8, true, N88_TICK_OK) && guest.board.pmu_config.pins_programmed == 0xff);
    CHECK(!pmu_bytes(0x50, b, 8, false, N88_TICK_OK) && !memcmp(guest.pmu_inputs.pins, a, 8));
    CHECK(!pmu_bytes(5, status, 4, false, N88_TICK_OK));
    CHECK(!pmu_bytes(1, status, 4, false, N88_TICK_I2C0));
    CHECK(!guest.board.pmu_events.configured && !guest.board.pmu_events.pending);
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_control(void) {
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}};
    const uint8_t initial = 0x85, changed = 0x95, other = 0x96;
    o.pmu_inputs.control = initial;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.has_control = true;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x0d, &initial, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x0d, &changed, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x0d, &changed, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x0d, &other, 1, true, N88_TICK_I2C0));
    CHECK(guest.board.pmu_control_initial == initial && guest.board.pmu_control_value == changed);
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_report(void) {
    const uint8_t bytes[2] = {0x21, 0};
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}};
    o.pmu_inputs.report = bytes[0];
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.has_report = true;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x0e, bytes, 1, false, N88_TICK_OK));
    CHECK(guest.pmu_report_sequence == 1);
    CHECK(!pmu_bytes(0x0e, bytes, 1, false, N88_TICK_I2C0));
    CHECK(guest.pmu_report_sequence == 1);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x0e, bytes, 1, true, N88_TICK_I2C0) && !guest.pmu_report_sequence);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x0e, bytes, 2, false, N88_TICK_I2C0) && !guest.pmu_report_sequence);
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_name(void) {
    const uint8_t input[4] = {0x78, 0x56, 0x34, 0x12}, value[4] = {0x11, 0x22, 0x33, 0x44};
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}, .pmu_setup = true};
    o.pmu_inputs.saved_name = 0x12345678;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.has_saved_name = true;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_saved = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x68, input, 4, false, N88_TICK_OK));
    CHECK(!guest.pmu_name_written);
    CHECK(!pmu_bytes(0x68, value, 4, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x68, value, 4, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x68, input, 1, true, N88_TICK_I2C0));
    CHECK(guest.pmu_name_written && !memcmp(value, guest.pmu_name, sizeof value));
    CHECK(guest.pmu_inputs.saved_name == 0x12345678 && !guest.board.pmu_saved.programmed);
    n88_handoff_free(&guest);
    o.pmu_inputs.has_saved_name = false;
    o.pmu_inputs.saved_name = 0;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x68, input, 4, false, N88_TICK_I2C0));
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x68, value, 4, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x68, value, 4, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x69, input, 4, false, N88_TICK_I2C0));
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_saved(void) {
    const uint8_t data[4] = {0x32, 0x10, 0x98, 0x54};
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}, .pmu_saved = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x61, data, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x61, data, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x62, data, 1, false, N88_TICK_I2C0));
    CHECK(guest.board.pmu_saved.programmed == 2 && !guest.board.pmu_saved.configured);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!guest.board.pmu_saved.programmed);
    for (unsigned i = 0; i < 4; ++i)
        CHECK(!pmu_bytes(0x60 + i, data + i, 1, true, N88_TICK_OK));
    for (unsigned i = 0; i < 4; ++i)
        CHECK(!pmu_bytes(0x60 + i, data + i, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x61, data, 2, true, N88_TICK_I2C0));
    CHECK(guest.board.pmu_saved.programmed == 15 && !memcmp(guest.board.pmu_saved.value, data, 4));
    n88_handoff_free(&guest);
    o.pmu_saved = false;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x61, data, 1, true, N88_TICK_I2C0));
    CHECK(!guest.board.pmu_saved.programmed);
    n88_handoff_free(&guest);
    o.pmu_inputs.saved_mask = 8;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_saved = true;
    o.pmu_inputs.saved_mask = 16;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.saved_mask = 0;
    o.pmu_inputs.saved[3] = data[3];
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.saved_mask = 8;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x63, data + 3, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x63, data, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x63, data, 1, false, N88_TICK_OK));
    CHECK(guest.board.pmu_saved.initial[3] == data[3] && guest.board.pmu_saved.value[3] == data[0]);
    CHECK(!pmu_bytes(0x60, data, 1, false, N88_TICK_I2C0));
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_reg26(void) {
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}};
    const uint8_t initial = 0xf5, masked = 0xc1, changed = 0xc9, bad = 0xc8;
    o.pmu_inputs.reg26 = initial;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_inputs.has_reg26 = true;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x26, &initial, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &masked, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &masked, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &changed, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &changed, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &bad, 1, true, N88_TICK_I2C0));
    CHECK(guest.pmu_reg26 == changed && guest.pmu_inputs.reg26 == initial);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x26, &initial, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x26, &changed, 1, true, N88_TICK_I2C0));
    CHECK(guest.pmu_reg26 == initial);
    n88_handoff_free(&guest);
    o.pmu_inputs.has_reg26 = false;
    o.pmu_inputs.reg26 = 0;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x26, &initial, 1, false, N88_TICK_I2C0));
    n88_handoff_free(&guest);
    return 0;
}

static int test_pmu_rails(void) {
    n88_options_t o = {.sensors = true, .pmu0 = {.mode = N88_PMU0_SAMPLE}};
    n88_pmu_inputs_t *p = &o.pmu_inputs;
    const uint8_t first = 0x19, second = 0x12, bad = 0x72, last = 0;
    CHECK(!n88_pmu_add_rail(NULL, 0x14, 0));
    CHECK(!n88_pmu_add_rail(p, 0x15, 0));
    CHECK(n88_pmu_add_rail(p, 0x14, first) && !n88_pmu_add_rail(p, 0x14, first));
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.pmu_setup = true;
    CHECK(n88_pmu_add_rail(p, 0x2f, last));
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x14, &first, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x14, &second, 1, true, N88_TICK_OK));
    CHECK(!pmu_bytes(0x14, &second, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x2f, &last, 1, false, N88_TICK_OK));
    CHECK(!pmu_bytes(0x2d, &last, 1, false, N88_TICK_I2C0));
    CHECK(guest.board.pmu_voltage.configured == 0x21 && guest.board.pmu_voltage.programmed == 1);
    n88_handoff_free(&guest);
    CHECK(n88_pmu_add_rail(p, 0x23, 0x40) && n88_pmu_add_rail(p, 0x2c, 1));
    CHECK(n88_pmu_add_rail(p, 0x2d, 2) && n88_pmu_add_rail(p, 0x2e, 3));
    CHECK(!n88_pmu_add_rail(p, 0x2e, 4));
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    CHECK(!pmu_bytes(0x14, &bad, 1, true, N88_TICK_I2C0));
    CHECK(guest.board.pmu_voltage.configured == 0x3f && !guest.board.pmu_voltage.programmed);
    n88_handoff_free(&guest);
    p->rail_count = 7;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    p->rail_count = 2;
    p->rails[1] = p->rails[0];
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    return 0;
}

static int test_pmu_first_read(void) {
    const uint32_t base = S5L8920_I2C_BASE;
    arm_bus_t *b = &guest.bus;
    s5l8920_i2c_t *i = &guest.board.i2c[0];
    n88_options_t options = {.pmu0 = {.mode = N88_PMU0_SAMPLE}};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    options.sensors = true;
    for (unsigned n = 0; n < 2; ++n) {
        options.pmu0.sample = n ? 0xff : 0;
        CHECK(n88_handoff_init(&guest, tree, used, &options));
        b->write32(b->ctx, S5L8920_VIC_BASE + 0x10, 1u << S5L8920_I2C0_IRQ);
        CHECK(!sensor_request(0x74, 0, -1) && !wait_for_sensor(2160, N88_TICK_OK));
        CHECK(guest.pmu0_sequence == 1 && !i->active && guest.board.cpu.irq_line);
        CHECK(b->read32(b->ctx, base + 0x20) == options.pmu0.sample);
        b->write32(b->ctx, base + 12, 0x10);
        CHECK(!sensor_request(0x74, 0, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
        CHECK(i->active && !i->rx_count && !i->status && !guest.board.cpu.irq_line);
        CHECK(guest.pmu0_sequence == 1 && i->sequence == 2);
        n88_handoff_free(&guest);
    }
    options.pmu0.mode = N88_PMU0_PENDING;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    options.pmu0.sample = 0;
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(!sensor_request(0x74, 0, -1) && !wait_for_sensor(2160, N88_TICK_OK));
    for (unsigned t = 0; t < 1000; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(guest.pmu0_sequence == 1 && i->active && !i->rx_count && !i->status);
    CHECK(!guest.board.cpu.irq_line && guest.board.timebase_ticks == 3161);
    n88_handoff_free(&guest);
    options.pmu0.mode = N88_PMU0_SAMPLE;
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(!sensor_request(0x74, 1, -1) && !wait_for_sensor(2160, N88_TICK_I2C0));
    CHECK(!guest.pmu0_sequence && i->active && !i->rx_count && !i->status);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(!sensor_request(0x74, 0, 4) && !wait_for_sensor(1620, N88_TICK_I2C0));
    CHECK(!guest.pmu0_sequence && i->active && !i->status);
    n88_handoff_free(&guest);
    return 0;
}

static int test_nand_guards(void) {
    static const uint8_t empty_iboot[N88_IBOOT_SIZE], empty_llb[N88_LLB_SIZE];
    const arm_a8_config_t config = {ARM_A8_R3P2, 32, 32, 256};
    n88_nand_inputs_t samples = {0};
    n88_nand_report_t result = {.steps = 77};
    n88_options_t options = {.nand_ordinary = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.nand.steps);
    options = (n88_options_t){.nand = &samples};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    options.nand_iboot = empty_iboot;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    options.llb = empty_llb;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    options.nand = NULL;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.bus.ctx && !guest.nand.steps);
    CHECK(!n88_nand_discover(&samples, empty_iboot, empty_llb, tree, used, &config, &result));
    CHECK(result.steps == 77 && !result.irqs);
    samples.id[0][8][1] = 42;
    CHECK(!n88_nand_discover(&samples, empty_iboot, empty_llb, tree, used, &config, &result));
    CHECK(result.steps == 77 && !result.reads[0]);
    return 0;
}

static int test_sdhc(void) {
    const uint32_t gate = S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_SDHC_GATE;
    const uint32_t base = S5L8920_SDHC_BASE;
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(!n88_sdhc_attach(NULL, N88_SDHC_CLOCKED));
    CHECK(!n88_sdhc_attach(&guest, N88_SDHC_CLOCKED));
    for (int mode = N88_SDHC_STOPPED; mode <= N88_SDHC_CLOCKED; ++mode) {
        CHECK(n88_handoff_init(&guest, tree, used, NULL));
        CHECK(!n88_sdhc_attach(&guest, N88_SDHC_CLOCKED));
        CHECK(s5l8920_clock_gate_configure(m, S5L8920_SDHC_GATE, 15));
        CHECK(!n88_sdhc_attach(&guest, N88_SDHC_ABSENT));
        CHECK(!n88_sdhc_attach(&guest, (n88_sdhc_mode_t)9) && !guest.sdhc.initialized);
        CHECK(n88_sdhc_attach(&guest, (n88_sdhc_mode_t)mode) && m->sdhc == &guest.sdhc);
        CHECK(!n88_sdhc_attach(&guest, N88_SDHC_CLOCKED));
        b->write8(b->ctx, base + 0x2e, 9);
        b->write8(b->ctx, base + 0x2f, 7);
        CHECK(b->read8(b->ctx, base + 0x2f) == 7 && guest.sdhc.timeout == 9);
        b->write32(b->ctx, gate, 0);
        CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && !guest.sdhc_resets);
        CHECK(guest.sdhc.reset_pending == 7 && guest.sdhc.timeout == 9);
        b->write32(b->ctx, gate, 15);
        CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && !guest.sdhc_starts);
        if (mode == N88_SDHC_STOPPED) {
            CHECK(!guest.sdhc_resets && guest.sdhc.reset_pending == 7 && guest.sdhc.timeout == 9);
        } else {
            CHECK(guest.sdhc_resets == 1 && !guest.sdhc.reset_pending && !guest.sdhc.timeout);
            b->write16(b->ctx, base + 0x2c, 0x101);
            CHECK(b->read16(b->ctx, base + 0x2c) == 0x101 && !guest.sdhc.clock_stable);
            CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && n88_handoff_tick(&guest) == N88_TICK_OK);
            bool ready = mode == N88_SDHC_CLOCKED;
            CHECK(b->read16(b->ctx, base + 0x2c) == (ready ? 0x103 : 0x101));
            CHECK(guest.sdhc.clock_stable == ready && guest.sdhc_starts == (unsigned)ready);
            CHECK(guest.sdhc_resets == 1);
        }
        CHECK(!arm_bus_access_failed(b) && !m->cpu.cycles && !m->cpu.irq_line);
        b->write16(b->ctx, base + 0x0e, 1);
        CHECK(arm_bus_access_failed(b) && m->bus_failure.address == base + 0x0e);
        n88_handoff_free(&guest);
        CHECK(!m->ram && !m->sdhc && !guest.sdhc.initialized && !guest.sdhc_mode);
    }
    return 0;
}

static int test_vcores(void) {
    static const uint32_t cases[][3] = {
        {0x155, 1125, 1350}, {0xffc0ffff, 1125, 1350},
        {0x10000, 1000, 1175}, {0x80000, 975, 1200},
        {0x002bffff, 1050, 1300}, {0xffffffff, 1150, 1350}
    };
    n88_options_t o = {.swi_vcores = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    o.has_die = true;
    for (unsigned i = 0; i < sizeof cases / sizeof cases[0]; ++i) {
        o.die_high = cases[i][0];
        CHECK(n88_handoff_init(&guest, tree, used, &o));
        arm_bus_t *b = &guest.bus;
        CHECK(b->read32(b->ctx, S5L8920_CHIPID_BASE + 12) == cases[i][0]);
        CHECK(b->read32(b->ctx, N88_TREE_PA + vcores) == cases[i][1]);
        CHECK(b->read32(b->ctx, N88_TREE_PA + vcores + 4) == 1200);
        CHECK(b->read32(b->ctx, N88_TREE_PA + vcores + 8) == cases[i][2]);
        CHECK(!arm_bus_access_failed(b) && guest.unprepared[unknown]);
        n88_handoff_free(&guest);
    }
    tree[vcores + 11] = 1;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    tree[vcores + 11] = 0;
    tree[vcores - 4] = 11;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    tree[vcores - 4] = 12;
    tree[vcores - 36] = 'X';
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    tree[vcores - 36] = 's';
    CHECK(!guest.board.ram);
    return 0;
}

static int test_virtual_die(void) {
    static const uint32_t vectors[][4] = {
        {0, 0, 0, 0}, {0x12345678, 0x155, 0xcf115511, 0x28a},
        {0x12345678, 0xfffffd55, 0xcf115511, 0x28a},
        {0xffffffff, 0xffffffff, 0xffffffff, 0x3ff}
    };
    n88_options_t o = {.die_low = 1};
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!guest.board.chipid_configured && guest.unprepared[die_at] &&
          guest.unprepared[soc_at] && guest.unprepared[unique_at]);
    n88_handoff_free(&guest);
    o.has_die = true;
    for (unsigned i = 0; i < sizeof vectors / sizeof vectors[0]; ++i) {
        o.die_low = vectors[i][0];
        o.die_high = vectors[i][1];
        CHECK(n88_handoff_init(&guest, tree, used, &o));
        arm_bus_t *b = &guest.bus;
        CHECK(guest.board.chipid_configured == 12);
        CHECK(b->read32(b->ctx, S5L8920_CHIPID_BASE + 8) == o.die_low);
        CHECK(b->read32(b->ctx, S5L8920_CHIPID_BASE + 12) == o.die_high);
        CHECK(b->read32(b->ctx, N88_TREE_PA + die_at) == o.die_low);
        CHECK(b->read32(b->ctx, N88_TREE_PA + die_at + 4) == o.die_high);
        CHECK(b->read32(b->ctx, N88_TREE_PA + unique_at) == vectors[i][2]);
        CHECK(b->read32(b->ctx, N88_TREE_PA + unique_at + 4) == vectors[i][3]);
        CHECK(b->read32(b->ctx, N88_TREE_PA + soc_at) == 0x8920);
        CHECK(!arm_bus_access_failed(b) && !guest.board.cpu.cycles && !guest.board.timebase_ticks);
        CHECK(guest.unprepared[unknown] && guest.unprepared[chip]);
        CHECK(guest.unprepared[vcores] && guest.unprepared[vcores + 11]);
        n88_handoff_free(&guest);
    }
    tree[unique_at + 7] = 1;
    CHECK(!n88_handoff_init(&guest, tree, used, &o));
    tree[unique_at + 7] = 0;
    CHECK(!guest.board.ram && !guest.board.chipid_configured);
    return 0;
}

static int test_page_wait(void) {
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    const uint32_t base = S5L8920_FMI_BASE;
    for (unsigned wait = 0; wait < 2; ++wait) {
        CHECK(n88_handoff_init(&guest, tree, used, NULL));
        CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE, 15));
        CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE + 1, 15));
        CHECK(n88_fmi_attach(&guest, true));
        guest.wait_page = wait != 0;
        b->write32(b->ctx, base + 0x400, 1);
        b->write32(b->ctx, base + 0x408, 0x11111);
        b->write32(b->ctx, base + 0x40c, 1);
        b->write32(b->ctx, base + 0x414, 0x3000);
        b->write32(b->ctx, base + 0x418, 0xff800000);
        b->write32(b->ctx, base + 0x41c, 15);
        b->write32(b->ctx, base + 0x420, 4);
        b->write32(b->ctx, base + 0x410, 11);
        CHECK(!arm_bus_access_failed(b) && m->fmi[0]->pending);
        CHECK(n88_handoff_tick(&guest) == (wait ? N88_TICK_OK : N88_TICK_FMI));
        if (wait) {
            for (unsigned t = 0; t < 256; ++t) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
            uint32_t other = base + S5L8920_FMI_STRIDE;
            b->write32(b->ctx, other + 0x400, 1);
            b->write32(b->ctx, other + 0x414, 0xff);
            b->write32(b->ctx, other + 0x410, 1);
            CHECK(!arm_bus_access_failed(b) && m->fmi[1]->pending);
            CHECK(n88_handoff_tick(&guest) == N88_TICK_FMI && m->timebase_ticks == 258);
        }
        CHECK(guest.page_wait_since[0] == wait && !guest.page_wait_since[1]);
        CHECK(m->fmi[0]->pending && !m->fmi[0]->page_issued && !m->fmi[0]->status);
        CHECK(!m->fmi[0]->commands && !m->fmi[0]->stream_bytes && !m->cpu.irq_line);
        n88_handoff_free(&guest);
    }
    return 0;
}

static int test_fmi_ecc(void) {
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE, 15));
    CHECK(!n88_fmi_attach(&guest, true) && !guest.fmi[0].ecc_results);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE + 1, 15));
    CHECK(n88_fmi_attach(&guest, true) && !n88_fmi_attach(&guest, true));
    for (unsigned i = 0; i < 2; ++i) {
        const s5l8920_fmi_t *f = m->fmi[i];
        uint32_t base = S5L8920_FMI_BASE + S5L8920_FMI_STRIDE * i;
        CHECK(f && f->ecc_results == guest.ecc[i] && f->ecc_capacity == N88_FMI_ECC_WORDS);
        CHECK(f->ecc_pending_configured && !f->ecc_pending_known && !f->ecc_clear_seen);
        b->write32(b->ctx, base + 0x400, 1);
        b->write32(b->ctx, base + 0x80c, 1);
        CHECK(f->ecc_clear_seen && !f->ecc_count && !f->ecc_pending_known);
        b->write32(b->ctx, base + 0x810, 0x08);
        CHECK(f->ecc_pending_known == 0x08 && !f->ecc_pending);
        b->write32(b->ctx, base + 0x810, 0x60);
        CHECK(f->ecc_pending_known == 0x68 && !b->read32(b->ctx, base + 0x810));
        CHECK(!arm_bus_access_failed(b) && n88_handoff_tick(&guest) == N88_TICK_OK);
        CHECK(!f->commands && !f->ecc_count && !f->ecc_pending && !f->interrupt_pending);
    }
    b->read32(b->ctx, S5L8920_FMI_BASE + 0x80c);
    CHECK(arm_bus_access_failed(b) && m->bus_failure.address == S5L8920_FMI_BASE + 0x80c);
    CHECK(!m->fmi[0]->ecc_count && !m->fmi[1]->ecc_count && !m->cpu.irq_line);
    n88_handoff_free(&guest);
    CHECK(!m->ram && !m->fmi[0] && !m->fmi[1] && !guest.fmi[0].ecc_results);
    return 0;
}

static int test_fmi(void) {
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(!n88_fmi_attach(NULL, false) && !n88_fmi_attach(&guest, false));
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!n88_fmi_attach(&guest, false) && !m->fmi[0] && !m->fmi[1]);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE, 15));
    CHECK(!n88_fmi_attach(&guest, false) && !m->fmi[0] && !m->fmi[1]);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_FMI_GATE + 1, 15));
    CHECK(n88_fmi_attach(&guest, false) && !n88_fmi_attach(&guest, false));
    for (unsigned i = 0; i < 2; ++i) {
        uint32_t base = S5L8920_FMI_BASE + S5L8920_FMI_STRIDE * i;
        CHECK(m->fmi[i] == &guest.fmi[i] && !m->fmi[i]->enabled && !m->fmi[i]->programmed);
        CHECK(!m->fmi[i]->ecc_results && !m->fmi[i]->ecc_pending_configured);
        b->write32(b->ctx, base + 0x400, 1);
        b->write32(b->ctx, base + 0x440, 0);
        b->write32(b->ctx, base + 0x010, 0);
        b->write32(b->ctx, base + 0x444, 0x31ffff);
        b->write32(b->ctx, base + 0x00c, 0x0f);
        b->write32(b->ctx, base + 0x814, 0);
        CHECK(m->fmi[i]->enabled && m->fmi[i]->programmed == 0x320);
        CHECK(!arm_bus_access_failed(b) && n88_handoff_tick(&guest) == N88_TICK_OK);
    }
    uint32_t base = S5L8920_FMI_BASE;
    b->write32(b->ctx, base + 0x408, 0x11111);
    b->write32(b->ctx, base + 0x40c, 1);
    b->write32(b->ctx, base + 0x414, 0xff);
    b->write32(b->ctx, base + 0x410, 1);
    CHECK(!arm_bus_access_failed(b) && m->fmi[0]->pending && !m->fmi[1]->pending);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_FMI && m->fmi[0]->pending);
    CHECK(!m->fmi[0]->commands && !m->fmi[0]->status && !m->fmi[0]->data_valid);
    CHECK(!m->cpu.cycles && !m->bus_failure.reason && m->timebase_ticks == 3);
    n88_handoff_free(&guest);
    CHECK(!m->fmi[0] && !m->fmi[1] && !m->ram);
    return 0;
}

static int test_iop(void) {
    const uint32_t reset = S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_IOP_RESET_GATE;
    const uint32_t clock = S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_IOP_DEPENDENCY_GATE;
    const uint32_t image = 0x40800000u;
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    CHECK(!n88_iop_attach(NULL) && !n88_iop_attach(&guest));
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!n88_iop_attach(&guest) && !m->iop && !guest.iop);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_IOP_RESET_GATE, 15));
    CHECK(!n88_iop_attach(&guest) && !m->iop && !guest.iop);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_IOP_DEPENDENCY_GATE, 15));
    CHECK(n88_iop_attach(&guest) && !n88_iop_attach(&guest));
    s5l8920_iop_t *p = m->iop;
    CHECK(p == &guest.iop->core && !p->reset_seen && p->cpu.arch == ARM_ARCH_V4T);
    CHECK(m->iop_reserved_base == N88_ARGS_PA &&
          m->iop_reserved_base + m->iop_reserved_size == N88_TREE_PA + N88_TREE_CAPACITY);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && !p->cpu.cycles);
    b->write32(b->ctx, reset, 0x8000000fu);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && p->reset_asserted && !p->cpu.cycles);
    b->write32(b->ctx, reset, 15);
    b->write32(b->ctx, image, 0xe3a0002au);      /* mov r0, #42 */
    b->write32(b->ctx, image + 4, 0xe3a01102u);  /* mov r1, #0x80000000 */
    b->write32(b->ctx, image + 8, 0xe5912000u);  /* ldr r2, [r1] */
    b->write32(b->ctx, S5L8920_IOP_BASE + 0x100, 0x10);
    b->write32(b->ctx, S5L8920_IOP_BASE + 0x118, S5L8920_IOP_BASE);
    b->write32(b->ctx, S5L8920_IOP_BASE + 0x110, image);
    b->write32(b->ctx, S5L8920_IOP_BASE + 0x114, 0x3ffff000u);
    b->write32(b->ctx, S5L8920_IOP_BASE + 0x100, 1);
    CHECK(p->running && !p->cpu.cycles && !arm_bus_access_failed(b));
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && p->cpu.cycles == 1);
    CHECK(p->cpu.r[0] == 42 && p->cpu.r[15] == 4);
    b->write32(b->ctx, clock, 0);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && p->cpu.cycles == 1);
    b->write32(b->ctx, clock, 15);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && p->cpu.cycles == 2);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_IOP && p->cpu.cycles == 2);
    CHECK(p->failure.reason && p->failure.pc == 8 && p->failure.address == 0x80000000u);
    CHECK(guest.iop->status == ARM_HALT && !m->bus_failure.reason && !m->cpu.cycles);
    CHECK(m->timebase_ticks == 6 && !guest.blocked_address);
    n88_handoff_free(&guest);
    CHECK(!guest.iop && !m->ram && !m->iop);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_IOP_RESET_GATE, 15));
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_IOP_DEPENDENCY_GATE, 15));
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && !n88_iop_attach(&guest));
    n88_handoff_free(&guest);
    return 0;
}

static int test_unavailable_slots(void) {
    const n88_options_t options = {.no_device_keys = true};
    s5l8920_t *m = &guest.board;
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!m->aes_key_disable.configured);
    n88_handoff_free(&guest);
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    CHECK(m->aes_key_disable.configured && m->aes_key_disable.value == UINT16_MAX);
    CHECK(!m->cdma && !m->clock_gate[S5L8920_CDMA_GATE].configured);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_CDMA_GATE, 15));
    arm_bus_t *b = &guest.bus;
    CHECK(b->read32(b->ctx, S5L8920_AES_KEY_DISABLE) == UINT16_MAX);
    b->write32(b->ctx, S5L8920_AES_KEY_DISABLE, 1);
    CHECK(b->read32(b->ctx, S5L8920_AES_KEY_DISABLE) == UINT16_MAX);
    CHECK(!arm_bus_access_failed(b) && !m->cpu.cycles);
    CHECK(s5l8920_reset(m) && m->aes_key_disable.value == UINT16_MAX);
    n88_handoff_free(&guest);
    CHECK(!m->aes_key_disable.configured);
    return 0;
}

static int test_audio_guards(void) {
    static const uint8_t empty[N88_LLB_SIZE];
    const arm_a8_config_t config = {ARM_A8_R3P2, 32, 32, 256};
    const n88_options_t options = {.audio_routes = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.board.audio_routing.channels);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    unsigned steps = 19;
    s5l8920_t *m = &guest.board;
    CHECK(!n88_llb_audio_init(m, empty, &config, &steps));
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_AUDIO_GATE, 15));
    CHECK(s5l8920_audio_configure_routes(m, 3));
    CHECK(!n88_llb_audio_init(m, NULL, &config, &steps));
    CHECK(!n88_llb_audio_init(m, empty, &config, &steps));
    CHECK(steps == 19 && !m->audio_routing.requested && !m->audio_routing.programmed);
    CHECK(!m->audio_nco.programmed && !m->bus_failure.reason && !m->cpu.cycles);
    n88_handoff_free(&guest);
    return 0;
}

static int test_swi(void) {
    CHECK(!n88_swi_attach(NULL));
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    arm_bus_t *b = &guest.bus;
    s5l8920_t *m = &guest.board;
    const uint32_t gate = S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_SWI_GATE;
    CHECK(!n88_swi_attach(&guest) && !guest.swi.configured && !m->swi);
    CHECK(s5l8920_clock_gate_configure(m, S5L8920_SWI_GATE, 0));
    CHECK(n88_swi_attach(&guest) && !n88_swi_attach(&guest));
    CHECK(!m->clock_gate[S5L8920_SWI_GATE].value && !guest.swi.known);
    b->write32(b->ctx, gate, 15);
    b->write32(b->ctx, S5L8920_SWI_BASE + 0x24, 0x3e80);
    b->write32(b->ctx, S5L8920_SWI_BASE, 0x103);
    b->write32(b->ctx, S5L8920_SWI_BASE + 0x18, 0x2345);
    b->write32(b->ctx, S5L8920_SWI_BASE + 0x14, 3);
    CHECK(!arm_bus_access_failed(b) && guest.swi.remaining == 77);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK && guest.swi.phase == 1);
    b->write32(b->ctx, gate, 0);
    for (unsigned i = 0; i < 200; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(guest.swi.phase == 1 && guest.swi.remaining == 77);
    b->write32(b->ctx, gate, 15);
    for (unsigned i = 0; i < 152; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    s5l8920_swi_request_t request;
    bool ready;
    CHECK(s5l8920_swi_peek(&guest.swi, &request, &ready) && !ready);
    CHECK(guest.swi.remaining == 1 && guest.swi.phase == 1);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(s5l8920_swi_peek(&guest.swi, &request, &ready) && ready);
    CHECK(request.sequence == 1 && request.word == 0x2345 && request.command == 3);
    CHECK(request.str_delay == 0x3e80 && request.control == 0x103);
    for (unsigned i = 0; i < 200; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(b->read32(b->ctx, S5L8920_SWI_BASE + 0x14) == 3);
    CHECK(!arm_bus_access_failed(b) && guest.swi.pending && !m->cpu.cycles);
    n88_handoff_free(&guest);
    CHECK(!guest.swi.configured && !m->swi);
    return 0;
}

static int test_dsim_inputs(void) {
    n88_dsim_inputs_t data = {0};
    n88_options_t options = {.readback = &data};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram);
    s5l8920_dsim_t d = {0};
    const s5l8920_dsim_input_t input = {
        {24000000, 0x0010010f, 0xffff, 0, UINT32_MAX}, 3, 2, 5, 7, 24000
    };
    CHECK(!n88_display_readback(&d, &data));
    const uint8_t panel[PINOT_PANEL_ID_BYTES] = {0};
    options.panel_identity = panel;
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram);
    CHECK(s5l8920_dsim_configure(&d, &input));
    CHECK(!n88_display_readback(NULL, &data) && !n88_display_readback(&d, NULL));
    data.bytes[0] = 1;
    CHECK(!n88_display_readback(&d, &data));
    data.bytes[0] = 8;
    data.bytes[7] = 1;
    CHECK(!n88_display_readback(&d, &data));
    data.bytes[7] = 0;
    data.bytes[4] = 2;
    data.bytes[20] = 0x34;
    data.bytes[21] = 0xab;
    data.bytes[22] = 0x56;
    data.bytes[23] = 1;
    CHECK(!n88_display_readback(&d, &data));
    data.bytes[23] = 0;
    data.bytes[135] = 0x91;
    CHECK(!n88_display_readback(&d, &data));
    CHECK(!d.readback_configured);
    data.bytes[3] = 0x80;
    CHECK(n88_display_readback(&d, &data));
    uint32_t value;
    CHECK(d.readback_initial.timer == S5L8920_DSIM_TIMER_REMAINING);
    CHECK(s5l8920_dsim_read(&d, 12, &value) && value == 0x56ab34);
    CHECK(s5l8920_dsim_read(&d, 124, &value) && value == 0x91000000);
    CHECK(!s5l8920_dsim_read(&d, 120, &value));
    data.bytes[20] = 0;
    CHECK(!n88_display_readback(&d, &data));
    CHECK(s5l8920_dsim_read(&d, 12, &value) && value == 0x56ab34);
    return 0;
}

static int test_display_guards(void) {
    static const uint8_t empty[N88_IBOOT_SIZE];
    const n88_options_t options = {.display_iboot = empty};
    const arm_a8_config_t config = {ARM_A8_R3P2, 32, 32, 256};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.board.ram && !guest.board.dsim);
    CHECK(n88_handoff_init(&guest, tree, used, NULL));
    CHECK(!guest.board.dsim && !guest.display.controller.configured);
    CHECK(s5l8920_clock_gate_configure(&guest.board, S5L8920_DSIM_GATE, 0));
    CHECK(!n88_display_init(&guest.display, &guest.board, NULL, &config, NULL, NULL));
    CHECK(!n88_display_init(&guest.display, &guest.board, empty, &config, NULL, NULL));
    CHECK(!guest.board.cpu.cycles && !guest.board.timebase_ticks && !guest.display.steps);
    CHECK(!guest.board.bus_failure.reason);
    n88_handoff_free(&guest);
    CHECK(!guest.board.ram && !guest.board.dsim && !guest.display.controller.configured);
    return 0;
}

static int test_nor_erased(void) {
    n88_options_t o = {.empty_config = true, .nor_erased = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &o) && !guest.spi0_storage);
    o.nor_empty_banks = true;
    CHECK(n88_handoff_init(&guest, tree, used, &o));
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    b->write32(b->ctx, S5L8920_GPIO_BASE + 4 * 148, 0x213);
    b->write32(b->ctx, S5L8920_CLOCK_SELECT_BASE + 4 * 19, 0xf01);
    CHECK(s5l8920_clock_gate_configure(m, 9, 15) && n88_spi0_attach(&guest));
    CHECK(guest.nor_erased && guest.spi0_storage);
    for (unsigned i = 0xfa000; i < 0xfc000; ++i) CHECK(guest.spi0_storage[i] == 0xff);
    for (unsigned i = 0; i < SST25VF080B_KNOWN_WORDS; ++i)
        CHECK(guest.spi0_flash.known_sectors[i] == (i == 7 ? 0xfc000000u : 0u));
    for (unsigned i = 0; i < 2400; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    const uint8_t end[] = {3, 0x0f, 0xbf, 0xff, 0xff, 0xff};
    CHECK(!spi0_request(end, sizeof end));
    for (unsigned i = 0; i < 96; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    for (unsigned i = 0; i < 5; ++i) CHECK(b->read32(b->ctx, S5L8920_SPI_BASE + 0x20) == 0xff);
    CHECK(b->read32(b->ctx, S5L8920_SPI_BASE + 0x20) == 0x5a);
    b->write32(b->ctx, S5L8920_GPIO_BASE + 4 * 148, 0x213);
    const uint8_t prior[] = {3, 0x0f, 0x9f, 0xff, 0xff};
    CHECK(!spi0_request(prior, sizeof prior));
    for (unsigned i = 0; i < 79; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(n88_handoff_tick(&guest) == N88_TICK_SPI0 && guest.spi0_flash.address == 0xf9fff);
    CHECK(guest.spi0_bytes == 10 && !arm_bus_access_failed(b));
    n88_handoff_free(&guest);
    CHECK(!guest.nor_erased && !guest.spi0_storage);
    return 0;
}

static int test_nor_banks(void) {
    n88_options_t options = {.nor_empty_banks = true};
    CHECK(!n88_handoff_init(&guest, tree, used, &options));
    CHECK(!guest.spi0_storage && !guest.board.ram);
    options.empty_config = true;
    CHECK(n88_handoff_init(&guest, tree, used, &options));
    s5l8920_t *m = &guest.board;
    arm_bus_t *b = &guest.bus;
    uint8_t *copy = m->ram + (N88_TREE_PA - S5L8920_RAM_BASE) + proxy;
    CHECK(guest.spi0_storage && !guest.spi0_flash.initialized);
    CHECK(!memcmp(guest.spi0_storage + 0xfc000, copy, S5L8920_NVRAM_PROXY_SIZE));
    CHECK(!memcmp(guest.spi0_storage + 0xfe000, copy, S5L8920_NVRAM_PROXY_SIZE));
    CHECK(copy[0] == 0x5a && copy[1] == 0x82);
    copy[0] = 0;
    CHECK(guest.spi0_storage[0xfc000] == 0x5a && guest.spi0_storage[0xfe000] == 0x5a);
    b->write32(b->ctx, S5L8920_GPIO_BASE + 4 * 148, 0x213);
    b->write32(b->ctx, S5L8920_CLOCK_SELECT_BASE + 4 * 19, 0xf01);
    CHECK(s5l8920_clock_gate_configure(m, 9, 15) && n88_spi0_attach(&guest));
    CHECK(guest.spi0_flash.image == guest.spi0_storage);
    for (unsigned i = 0; i < SST25VF080B_KNOWN_WORDS; ++i)
        CHECK(guest.spi0_flash.known_sectors[i] == (i == 7 ? 0xf0000000u : 0u));
    for (unsigned i = 0; i < 2400; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);

    /* Two reads through SPI cross the physical bank boundary and then the
     * end of the chip. The first byte of sector zero must remain unknown. */
    const uint8_t read[] = {3, 0x0f, 0xdf, 0xff, 0xff, 0xff};
    CHECK(!spi0_request(read, sizeof read));
    for (unsigned i = 0; i < 96; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    for (unsigned i = 0; i < 4; ++i) CHECK(b->read32(b->ctx, S5L8920_SPI_BASE + 0x20) == 0xff);
    CHECK(b->read32(b->ctx, S5L8920_SPI_BASE + 0x20) == guest.spi0_storage[0xfdfff]);
    CHECK(b->read32(b->ctx, S5L8920_SPI_BASE + 0x20) == 0x5a);
    b->write32(b->ctx, S5L8920_GPIO_BASE + 4 * 148, 0x213);
    const uint8_t wrap[] = {3, 0x0f, 0xff, 0xff, 0xff, 0xff};
    CHECK(!spi0_request(wrap, sizeof wrap));
    for (unsigned i = 0; i < 95; ++i) CHECK(n88_handoff_tick(&guest) == N88_TICK_OK);
    CHECK(guest.spi0_bytes == 11 && n88_handoff_tick(&guest) == N88_TICK_SPI0);
    CHECK(guest.spi0_bytes == 11 && !guest.spi0_flash.address && !m->bus_failure.reason);
    n88_handoff_free(&guest);
    CHECK(!guest.spi0_storage && !guest.spi0_flash.image && !guest.board.ram);
    n88_handoff_free(&guest);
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

    CHECK(!test_empty_config());
    CHECK(!test_platform());
    CHECK(!test_product());
    CHECK(!test_gpio());
    CHECK(!test_dart());
    CHECK(!test_spi0());
    CHECK(!test_sensors());
    CHECK(!test_trim());
    CHECK(!test_pmu_first_read());
    CHECK(!test_pmu_setup());
    CHECK(!test_pmu_inputs());
    CHECK(!test_pmu_control());
    CHECK(!test_pmu_reg26());
    CHECK(!test_pmu_saved());
    CHECK(!test_pmu_name());
    CHECK(!test_pmu_report());
    CHECK(!test_pmu_rails());
    CHECK(!test_display_guards());
    CHECK(!test_dsim_inputs());
    CHECK(!test_swi());
    CHECK(!test_audio_guards());
    CHECK(!test_unavailable_slots());
    CHECK(!test_iop());
    CHECK(!test_sdhc());
    CHECK(!test_fmi());
    CHECK(!test_fmi_ecc());
    CHECK(!test_page_wait());
    CHECK(!test_virtual_die());
    CHECK(!test_vcores());
    CHECK(!test_nand_guards());
    CHECK(!test_nor_banks());
    CHECK(!test_nor_erased());

    /* The CLI validates the complete LLB before the isolated call.
     * An immediate return in a synthetic unit case cannot provide clocks. */
    static uint8_t incomplete[N88_LLB_SIZE];
    incomplete[0x86a8] = 0x70;
    incomplete[0x86a9] = 0x47; /* BX LR */
    n88_options_t early = {.llb = incomplete};
    CHECK(!n88_handoff_init(&guest, tree, used, &early));
    CHECK(!guest.board.ram && !guest.bus.ctx && !guest.clocks.steps);
    /* LDR r0,[r0] attempts an unbacked read at zero. */
    incomplete[0x86a8] = 0x00;
    incomplete[0x86a9] = 0x68;
    CHECK(!n88_handoff_init(&guest, tree, used, &early));
    CHECK(!guest.board.ram && !guest.bus.ctx && !guest.clocks.pll_reads);
    n88_options_t options = {.has_seed = true, .seed = 0xa5c3};
    CHECK(n88_handoff_init(&guest, tree, used, &options));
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
    CHECK(b->read16(b->ctx, N88_TREE_PA + seed_at) == options.seed);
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
