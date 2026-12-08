// SPDX-License-Identifier: MIT
//
// AnyConsole input channel for C/C++ cores.
// Implementation: runtime/ipc (Rust), distributed as libanyconsole_ipc.so
// inside the core-api AAR.
//
// Usage in the core:
//   1. In ICore::setInputChannel(pfd): ch = aci_input_open(pfd.get()); close your pfd.
//   2. Once per frame, at the point where the emulator reads the controller:
//        AciPadState s;
//        if (aci_input_poll(ch, 0, &s)) { ... s.buttons, s.axes[ACI_AXIS_LX] ... }
//   3. When unloading the game: aci_input_close(ch).
//
// One reader per channel: do not call aci_input_poll on the same channel from two threads.
//
// Windows: the implementation is anyconsole_ipc.dll (runtime/ipc). The shell passes the
// mapping HANDLE (inherited, read-only) on the core's command line;
// pass its value to aci_input_open instead of the fd (Windows handles
// fit in 32 bits). There, time_ns and aci_now_ns use QueryPerformanceCounter.

#ifndef ANYCONSOLE_IPC_H
#define ANYCONSOLE_IPC_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define ACI_PORTS 4
#define ACI_AXES 6

enum {
    ACI_AXIS_LX = 0,
    ACI_AXIS_LY = 1,
    ACI_AXIS_RX = 2,
    ACI_AXIS_RY = 3,
    ACI_AXIS_L2 = 4,
    ACI_AXIS_R2 = 5,
};

// Buttons: same values as ICore::BUTTON_* (ICore.aidl).

typedef struct AciPadState {
    uint64_t time_ns;      // CLOCK_MONOTONIC of when the shell wrote it
    uint32_t buttons;      // ICore::BUTTON_* mask
    float axes[ACI_AXES];  // sticks from -1 to 1; triggers from 0 to 1
} AciPadState;

typedef struct AciChannel AciChannel;

// NULL if the fd (or HANDLE, on Windows) is not a valid channel. Duplicates the
// fd/handle: the caller closes its own.
AciChannel* aci_input_open(int fd);

// false if the port does not exist or the shell stalled in the middle of a write
// (in that case *out is unchanged).
bool aci_input_poll(AciChannel* channel, uint32_t port, AciPadState* out);

void aci_input_close(AciChannel* channel);

// CLOCK_MONOTONIC in ns, to compare with AciPadState::time_ns.
uint64_t aci_now_ns(void);

#ifdef __cplusplus
}
#endif

#endif  // ANYCONSOLE_IPC_H
