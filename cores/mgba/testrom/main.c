// SPDX-License-Identifier: MIT
// AnyConsole test ROM (original homebrew, nothing third-party).
//
// - background with an animated gradient: if it stutters, a frame was dropped;
// - white square moves with the D-pad;
// - A lights up red and plays 440 Hz; B lights up green and plays 660 Hz;
//   L/R change the square's size; Start brings the square back to the center.
#include <stdint.h>

#define REG16(a) (*(volatile uint16_t *)(a))
#define REG32(a) (*(volatile uint32_t *)(a))
#define DISPCNT  REG16(0x04000000)
#define VCOUNT   REG16(0x04000006)
#define SND1SWP  REG16(0x04000060)
#define SND1ENV  REG16(0x04000062)
#define SND1FRQ  REG16(0x04000064)
#define SNDCNT_L REG16(0x04000080)
#define SNDCNT_H REG16(0x04000082)
#define SNDCNT_X REG16(0x04000084)
#define KEYINPUT REG16(0x04000130)
#define DMA3SAD  REG32(0x040000D4)
#define DMA3DAD  REG32(0x040000D8)
#define DMA3CNT  REG32(0x040000DC)
#define VRAM ((volatile uint32_t *)0x06000000)

enum { KEY_A = 1, KEY_B = 2, KEY_START = 8, KEY_RIGHT = 16, KEY_LEFT = 32,
       KEY_UP = 64, KEY_DOWN = 128, KEY_R = 256, KEY_L = 512 };
enum { W = 240, H = 160 };

static inline uint16_t rgb(int r, int g, int b) { return (uint16_t)(r | g << 5 | b << 10); }

static void wait_vblank(void) {
    while (VCOUNT >= H) {}
    while (VCOUNT < H) {}
}

// Channel 1, 50% square wave. Frequency = 131072 / (2048 - n).
static void tone(int n) {
    SND1ENV = n ? 0x6080 : 0x0080; // volume 6 of 15: a pure square wave is startling
    SND1FRQ = 0x8000 | (n ? n : 1750);
}

// Fills `words` 32-bit words with the same value, via DMA (the CPU reading
// from ROM can't redraw the whole screen in one frame).
static void fill32(volatile uint32_t *dst, uint32_t value, int words) {
    volatile uint32_t src = value;
    DMA3SAD = (uint32_t)&src;
    DMA3DAD = (uint32_t)dst;
    DMA3CNT = (uint32_t)words | 0x85000000; // enable, 32 bits, fixed source
}

int main(void) {
    DISPCNT = 0x0403; // mode 3 (240x160 bitmap, 15 bits), BG2 on
    SNDCNT_X = 0x80;  // sound on
    SNDCNT_L = 0x1155; // channel 1 on both sides, volume 5 of 7
    SNDCNT_H = 0x0002; // PSG a 100%
    SND1SWP = 0;

    int x = W / 2, y = H / 2, size = 16, frame = 0, playing = 0;
    for (;;) {
        uint16_t keys = ~KEYINPUT & 0x3FF;
        if (keys & KEY_RIGHT) x += 2;
        if (keys & KEY_LEFT) x -= 2;
        if (keys & KEY_DOWN) y += 2;
        if (keys & KEY_UP) y -= 2;
        if (keys & KEY_L) size = 8;
        if (keys & KEY_R) size = 32;
        if (keys & KEY_START) { x = W / 2; y = H / 2; size = 16; }
        if (x < 0) x = 0;
        if (y < 0) y = 0;
        if (x > W - size) x = W - size;
        if (y > H - size) y = H - size;
        int a = (keys & KEY_A) != 0, b = (keys & KEY_B) != 0;
        int note = a ? 1750 : b ? 1849 : 0; // 440 Hz and 660 Hz
        if (note != playing) { tone(note); playing = note; }

        wait_vblank();
        int red = a ? 24 : 0, green = b ? 24 : 0;
        for (int row = 0; row < H; row++) {
            uint16_t c = rgb(red, green, ((row + frame) >> 2) & 31);
            fill32(VRAM + row * (W / 2), c | (uint32_t)c << 16, W / 2);
        }
        for (int row = y; row < y + size; row++) {
            volatile uint16_t *p = (volatile uint16_t *)VRAM + row * W + x;
            for (int i = 0; i < size; i++) p[i] = 0x7FFF;
        }
        frame++;
    }
}
