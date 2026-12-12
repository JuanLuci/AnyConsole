// SPDX-License-Identifier: MIT
package com.anyconsole.core.pkg

import java.io.IOException

/**
 * A core package that can't be installed, with a [reason] the app turns into a
 * sentence in the user's language. The message is the technical detail, in English.
 */
class PackageRejected(val reason: Reason, message: String, cause: Throwable? = null) : IOException(message, cause) {

    enum class Reason {
        /** Missing files, a bad core.json, a path that leaves the package. */
        DAMAGED,

        /** core.json in a format this app doesn't read yet: the app needs updating. */
        NEWER_APP,
    }
}
