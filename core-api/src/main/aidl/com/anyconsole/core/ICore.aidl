// SPDX-License-Identifier: MIT
package com.anyconsole.core;

import android.os.ParcelFileDescriptor;
import android.view.Surface;

// Contrato entre o shell e cada core (plugin APK).
// O core implementa este Service; o shell se conecta via bindService().
interface ICore {
    void loadGame(in ParcelFileDescriptor rom);
    void setSurface(in Surface surface);
    void sendInput(int port, int buttons, float lx, float ly);
    byte[] saveState();
    void loadState(in byte[] state);
}
