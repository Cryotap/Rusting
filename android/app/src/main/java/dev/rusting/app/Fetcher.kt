package dev.rusting.app

import java.io.BufferedInputStream
import java.io.File
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.Executors
import java.util.zip.ZipFile

/**
 * Fetches pages for the launcher using Android's own HTTPS. It listens on this
 * phone only and answers nobody who does not know the key. See phone.rs.
 */
class Fetcher {
    private val server = ServerSocket(0, 64, InetAddress.getByName("127.0.0.1"))
    private val workers = Executors.newFixedThreadPool(24)
    val address = "127.0.0.1:${server.localPort}"
    val key = ByteArray(24).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }

    fun start() {
        Thread {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: continue
                workers.execute { runCatching { socket.use(::answer) } }
            }
        }.start()
    }

    fun stop() {
        server.close()
        workers.shutdownNow()
    }

    private fun line(input: InputStream): String {
        val out = java.io.ByteArrayOutputStream()
        while (true) {
            val b = input.read()
            if (b < 0 || b == '\n'.code) break
            require(out.size() < 16_384)
            out.write(b)
        }
        return out.toString("UTF-8")
    }

    private fun answer(socket: Socket) {
        socket.soTimeout = 10_000
        val input = BufferedInputStream(socket.getInputStream())
        if (!MessageDigest.isEqual(line(input).toByteArray(), key.toByteArray())) return
        val mode = line(input)
        val url = line(input)
        val file = line(input)
        val headers = List(line(input).toInt().coerceIn(0, 32)) { line(input) }
        val body = ByteArray(line(input).toInt().coerceIn(0, 1 shl 20))
        var read = 0
        while (read < body.size) {
            val n = input.read(body, read, body.size - read)
            require(n > 0)
            read += n
        }
        val out = socket.getOutputStream()
        val data = try {
            fetch(mode, url, file, headers, body)
        } catch (e: Exception) {
            out.write("err ${e.message?.replace('\n', ' ') ?: e.javaClass.simpleName}\n".toByteArray())
            return
        }
        out.write("ok ${data.size}\n".toByteArray())
        out.write(data)
        out.flush()
    }

    private fun unzip(archive: File, into: File) {
        val root = into.canonicalFile
        ZipFile(archive).use { zip ->
            for (entry in zip.entries()) {
                val to = File(root, entry.name).canonicalFile
                // an entry must not reach outside the folder it is unpacked into
                require(to == root || to.path.startsWith(root.path + File.separator)) { "bad archive" }
                if (entry.isDirectory) {
                    to.mkdirs()
                } else {
                    to.parentFile?.mkdirs()
                    zip.getInputStream(entry).use { from -> to.outputStream().use { from.copyTo(it) } }
                }
            }
        }
    }

    private fun fetch(mode: String, url: String, file: String, headers: List<String>, body: ByteArray): ByteArray {
        // not a fetch: Android has no unzip the launcher could run
        if (mode == "unzip") {
            unzip(File(url), File(file))
            return ByteArray(0)
        }
        require(url.startsWith("https://")) { "only HTTPS" }
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000
        c.readTimeout = 60_000
        c.setRequestProperty("User-Agent", "rusting-client/0.1.0")
        // requests that carry secrets are not passed on anywhere else
        c.instanceFollowRedirects = mode != "send"
        for (h in headers) {
            val colon = h.indexOf(':')
            if (colon > 0) c.setRequestProperty(h.substring(0, colon), h.substring(colon + 1).trim())
        }
        // a finished request leaves its connection open for the next file
        var finished = false
        try {
            if (body.isNotEmpty()) {
                c.doOutput = true
                c.outputStream.use { it.write(body) }
            }
            val status = c.responseCode
            // sign-in services explain themselves in the body of an error
            if (mode == "send") {
                val stream = if (status >= 400) c.errorStream else c.inputStream
                return stream?.use { it.readBytes() } ?: ByteArray(0)
            }
            check(status in 200..299) { "the server answered $status" }
            c.inputStream.use { stream ->
                if (mode == "file") {
                    File(file).outputStream().use { stream.copyTo(it) }
                    finished = true
                    return ByteArray(0)
                }
                return stream.readBytes().also { finished = true }
            }
        } finally {
            if (!finished) c.disconnect()
        }
    }
}
