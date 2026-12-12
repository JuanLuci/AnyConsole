package com.anyconsole.shell.errors

import com.anyconsole.core.pkg.PackageRejected
import com.anyconsole.shell.R
import com.anyconsole.shell.library.Archives
import com.anyconsole.shell.store.CoreStore
import org.json.JSONException
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.IOException
import java.net.ConnectException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import java.util.zip.ZipException

class FailureTest {

    @Test
    fun failuresTheUserCanFixHaveTheirOwnKind() {
        assertEquals(Failure(FailureKind.NO_CONNECTION), Failure.of(UnknownHostException("github.com")))
        assertEquals(Failure(FailureKind.NO_CONNECTION), Failure.of(ConnectException("Connection refused")))
        assertEquals(Failure(FailureKind.NO_CONNECTION), Failure.of(SocketTimeoutException("connect timed out")))
        assertEquals(Failure(FailureKind.CHECKSUM), Failure.of(CoreStore.ChecksumMismatch("sha256 a, expected b")))
        assertEquals(Failure(FailureKind.NO_SPACE), Failure.of(IOException("write failed: ENOSPC (No space left on device)")))
        assertEquals(Failure(FailureKind.DAMAGED), Failure.of(PackageRejected(PackageRejected.Reason.DAMAGED, "no core.json in the package")))
        assertEquals(Failure(FailureKind.NEWER_APP), Failure.of(PackageRejected(PackageRejected.Reason.NEWER_APP, "core.json in format 2")))
        assertEquals(Failure(FailureKind.DAMAGED), Failure.of(ZipException("zip END header not found")))
        assertEquals(Failure(FailureKind.DAMAGED), Failure.of(JSONException("Unterminated object")))
        assertEquals(Failure(FailureKind.DAMAGED), Failure.of(Archives.Unreadable(Archives.Reason.DAMAGED)))
    }

    @Test
    fun theCauseCountsToo() {
        // How a full disk usually arrives: an IOException wrapping the errno.
        val full = IOException("copy failed", IOException("write failed: ENOSPC (No space left on device)"))
        assertEquals(Failure(FailureKind.NO_SPACE), Failure.of(full))
        assertEquals(Failure(FailureKind.NO_CONNECTION), Failure.of(RuntimeException("download", UnknownHostException("x"))))
        // The package's own reason wins over what it wraps.
        val bad = PackageRejected(PackageRejected.Reason.DAMAGED, "bad core.json", JSONException("x"))
        assertEquals(Failure(FailureKind.DAMAGED), Failure.of(bad))
    }

    @Test
    fun anythingElseKeepsItsDetailAsItCame() {
        assertEquals(Failure(FailureKind.OTHER, "HTTP 500 at https://x.test/catalog.json"), Failure.of(CoreStore.HttpError(500, "https://x.test/catalog.json")))
        assertEquals(Failure(FailureKind.OTHER, "IllegalStateException"), Failure.of(IllegalStateException()))
        assertEquals(Failure(FailureKind.OTHER, "NullPointerException"), Failure.of(NullPointerException(" ")))
        // An archive that is only encrypted or split has its own sentences where it's added, not here.
        assertEquals(FailureKind.OTHER, Failure.of(Archives.Unreadable(Archives.Reason.ENCRYPTED)).kind)
    }

    @Test
    fun aCoreKeepsItsOwnWordsAsTheDetail() {
        // Old cores answer in Portuguese, and the message often names the missing BIOS.
        val said = "Falta a BIOS scph5501.bin na pasta system"
        assertEquals(Failure(FailureKind.CORE_REFUSED, said), Failure.fromCore(said))
        assertEquals(Failure(FailureKind.CORE_REFUSED, said), Failure.fromCore("  $said\n"))
        assertEquals(Failure(FailureKind.CORE_REFUSED), Failure.fromCore(null))
        assertEquals(Failure(FailureKind.CORE_REFUSED), Failure.fromCore(" "))
    }

    @Test
    fun everyKindHasItsOwnSentence() {
        val sentences = FailureKind.entries.map { it.reason() }
        assertEquals(sentences.size, sentences.distinct().size)
        assertEquals(R.string.error_no_connection, FailureKind.NO_CONNECTION.reason())
        assertEquals(R.string.error_other, FailureKind.OTHER.reason())
    }
}
