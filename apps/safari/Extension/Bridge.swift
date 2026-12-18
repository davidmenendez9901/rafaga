// Forwards one IPC request (JSON, protocol in crates/rafaga-ipc) to the
// Ráfaga app over the Unix socket in the shared App Group container, and
// returns the app's JSON answer. Mirrors crates/rafaga-host: a status check
// ("ping") never starts the app; other commands start it if needed and
// retry for a few seconds. Errors use the same strings ("appNotRunning: …")
// so the extension handles both browsers alike.

import AppKit
import Foundation

enum Bridge {
    static let appGroup = "QK8UL8V9R2.app.rafaga"
    static let appBundleID = "app.rafaga.desktop"
    static let socketName = "rafaga.sock"
    /// Same limit as rafaga_ipc::MAX_LINE.
    static let maxLine = 256 * 1024
    static let launchWait: TimeInterval = 10
    static let ioTimeout: TimeInterval = 15

    static func handle(_ message: Any?) -> [String: Any] {
        guard let request = message as? [String: Any],
              JSONSerialization.isValidJSONObject(request),
              let body = try? JSONSerialization.data(withJSONObject: request),
              body.count <= maxLine
        else {
            return failure("invalid request")
        }
        guard let socket = socketPath() else {
            return failure("appNotRunning: App Group container unavailable")
        }
        do {
            return try send(body, to: socket)
        } catch {
            let mayLaunch = (request["cmd"] as? String) != "ping"
            guard mayLaunch, launchApp() else {
                return failure("appNotRunning: \(error.localizedDescription)")
            }
            let deadline = Date().addingTimeInterval(launchWait)
            var last = error
            while Date() < deadline {
                Thread.sleep(forTimeInterval: 0.2)
                do { return try send(body, to: socket) } catch { last = error }
            }
            return failure("appNotRunning: \(last.localizedDescription)")
        }
    }

    static func failure(_ message: String) -> [String: Any] {
        ["ok": false, "error": message]
    }

    static func socketPath() -> String? {
        FileManager.default
            .containerURL(forSecurityApplicationGroupIdentifier: appGroup)?
            .appendingPathComponent(socketName).path
    }

    /// Starts Ráfaga in the background, like `open -g -b app.rafaga.desktop`.
    static func launchApp() -> Bool {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: appBundleID) else {
            return false
        }
        let config = NSWorkspace.OpenConfiguration()
        config.activates = false
        let done = DispatchSemaphore(value: 0)
        var ok = false
        NSWorkspace.shared.openApplication(at: url, configuration: config) { app, _ in
            ok = app != nil
            done.signal()
        }
        _ = done.wait(timeout: .now() + launchWait)
        return ok
    }

    /// One request per connection: write a line, read a line.
    static func send(_ body: Data, to path: String) throws -> [String: Any] {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { throw posixError() }
        defer { close(fd) }

        var timeout = timeval(tv_sec: Int(ioTimeout), tv_usec: 0)
        let tvSize = socklen_t(MemoryLayout<timeval>.size)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, tvSize)
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &timeout, tvSize)
        var noSigPipe: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noSigPipe, socklen_t(MemoryLayout<Int32>.size))

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let pathBytes = Array(path.utf8)
        guard pathBytes.count < MemoryLayout.size(ofValue: addr.sun_path) else {
            throw NSError(domain: NSPOSIXErrorDomain, code: Int(ENAMETOOLONG))
        }
        withUnsafeMutableBytes(of: &addr.sun_path) { buf in
            buf.copyBytes(from: pathBytes)
        }
        let connected = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard connected == 0 else { throw posixError() }

        var line = body
        line.append(UInt8(ascii: "\n"))
        try line.withUnsafeBytes { raw in
            var offset = 0
            while offset < raw.count {
                let n = write(fd, raw.baseAddress! + offset, raw.count - offset)
                guard n > 0 else { throw posixError() }
                offset += n
            }
        }

        var reply = Data()
        var chunk = [UInt8](repeating: 0, count: 4096)
        while !reply.contains(UInt8(ascii: "\n")) {
            let n = read(fd, &chunk, chunk.count)
            if n == 0 { break }
            guard n > 0 else { throw posixError() }
            reply.append(contentsOf: chunk[0..<n])
            guard reply.count <= maxLine + 1 else { return failure("reply too large") }
        }
        if let end = reply.firstIndex(of: UInt8(ascii: "\n")) {
            reply = reply[..<end]
        }
        guard let object = try? JSONSerialization.jsonObject(with: reply) as? [String: Any] else {
            return failure("invalid reply from Ráfaga")
        }
        return object
    }

    static func posixError() -> NSError {
        NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
    }
}
