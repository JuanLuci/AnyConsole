// SPDX-License-Identifier: MIT
//
// Canal de input do AnyConsole pra cores em C/C++.
// Implementação: runtime/ipc (Rust), distribuída como libanyconsole_ipc.so
// dentro do AAR do core-api.
//
// Uso no core:
//   1. Em ICore::setInputChannel(pfd): ch = aci_input_open(pfd.get()); feche o seu pfd.
//   2. Uma vez por frame, no ponto em que o emulador lê o controle:
//        AciPadState s;
//        if (aci_input_poll(ch, 0, &s)) { ... s.buttons, s.axes[ACI_AXIS_LX] ... }
//   3. Ao descarregar o jogo: aci_input_close(ch).
//
// Um leitor por canal: não chame aci_input_poll do mesmo canal em duas threads.
//
// Windows: a implementação é anyconsole_ipc.dll (runtime/ipc). O shell passa o
// HANDLE do mapeamento (herdado, só leitura) na linha de comando do core;
// passe o valor dele em aci_input_open no lugar do fd (handles do Windows
// cabem em 32 bits). Lá, time_ns e aci_now_ns usam QueryPerformanceCounter.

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

// Botões: mesmos valores de ICore::BUTTON_* (ICore.aidl).

typedef struct AciPadState {
    uint64_t time_ns;      // CLOCK_MONOTONIC de quando o shell escreveu
    uint32_t buttons;      // máscara ICore::BUTTON_*
    float axes[ACI_AXES];  // sticks de -1 a 1; gatilhos de 0 a 1
} AciPadState;

typedef struct AciChannel AciChannel;

// NULL se o fd (ou HANDLE, no Windows) não for um canal válido. Duplica o
// fd/handle: o chamador fecha o dele.
AciChannel* aci_input_open(int fd);

// false se a porta não existir ou o shell travou no meio de uma escrita
// (nesse caso *out não muda).
bool aci_input_poll(AciChannel* channel, uint32_t port, AciPadState* out);

void aci_input_close(AciChannel* channel);

// CLOCK_MONOTONIC em ns, pra comparar com AciPadState::time_ns.
uint64_t aci_now_ns(void);

#ifdef __cplusplus
}
#endif

#endif  // ANYCONSOLE_IPC_H
