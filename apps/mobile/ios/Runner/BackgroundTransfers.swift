import Foundation
import os
import UIKit
import UserNotifications

/// iOS gives an app no open-ended background time, so when Ráfaga leaves
/// the screen the engine hands what is left of each download to a
/// background `URLSession`: one task per byte range (a whole segment in the
/// engine's database). iOS runs them on its own schedule, even after it
/// ends the app. A finished task's bytes are written into the file at
/// their offset and its segment id goes into a journal; when the app comes
/// back it cancels the rest and the engine credits the journal and goes on
/// at full speed (`Mobile::take_back` in Rust).
final class BackgroundTransfers: NSObject, URLSessionDownloadDelegate {
  static let shared = BackgroundTransfers()
  static let identifier = "dev.davidmenendez.rafaga.background"

  /// From `handleEventsForBackgroundURLSession`: tells iOS the events of a
  /// background launch are handled.
  var eventsDone: (() -> Void)?

  /// Delegate calls and journal changes run here, one at a time.
  private let queue: OperationQueue = {
    let q = OperationQueue()
    q.maxConcurrentOperationCount = 1
    q.name = "rafaga.background"
    return q
  }()

  private(set) lazy var session: URLSession = {
    let config = URLSessionConfiguration.background(withIdentifier: Self.identifier)
    config.sessionSendsLaunchEvents = true
    config.isDiscretionary = false
    config.httpMaximumConnectionsPerHost = 4
    // Cookies come with each download (from the engine), not from a jar.
    config.httpShouldSetCookies = false
    config.httpCookieAcceptPolicy = .never
    return URLSession(configuration: config, delegate: self, delegateQueue: queue)
  }()

  // MARK: Journal

  struct Item: Codable {
    var name: String
    var path: String
    var total: Int64
    /// Segment ids still to finish.
    var pending: [Int64]
    var failed = false
  }

  struct Texts: Codable {
    var done: String
    var failed: String
    var open: String
    var retry: String
  }

  struct Journal: Codable {
    var items: [Int64: Item] = [:]
    /// Segment ids whose bytes are in the file.
    var done: [Int64] = []
    var texts: Texts?
  }

  private var journal = Journal()

  private static let log = Logger(subsystem: "dev.davidmenendez.rafaga", category: "background")

  private static var journalURL: URL? {
    guard
      let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
        .first
    else { return nil }
    return dir.appendingPathComponent("background-transfers.json")
  }

  private override init() {
    super.init()
    if let url = Self.journalURL, let data = try? Data(contentsOf: url),
      let j = try? JSONDecoder().decode(Journal.self, from: data)
    {
      journal = j
    }
  }

  /// Call on the queue.
  private func save() {
    guard let url = Self.journalURL, let data = try? JSONEncoder().encode(journal) else { return }
    try? FileManager.default.createDirectory(
      at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: url, options: .atomic)
  }

  // MARK: Hand-off and take-back

  /// Starts a task per range of `plan` (the engine's `hand_off`).
  func start(plan: [[String: Any]], texts: Texts?) {
    queue.addOperation { [self] in
      if let texts { journal.texts = texts }
      for d in plan {
        guard let id = (d["id"] as? NSNumber)?.int64Value,
          let url = (d["url"] as? String).flatMap(URL.init(string:)),
          let path = d["path"] as? String,
          FilesChannel.document(path) != nil,
          let total = (d["total"] as? NSNumber)?.int64Value,
          let ranges = d["ranges"] as? [[NSNumber]]
        else { continue }
        var item = Item(
          name: d["name"] as? String ?? url.lastPathComponent, path: path, total: total,
          pending: [])
        for r in ranges where r.count == 3 {
          let (segment, start, end) = (r[0].int64Value, r[1].int64Value, r[2].int64Value)
          var request = URLRequest(url: url)
          request.setValue("bytes=\(start)-\(end)", forHTTPHeaderField: "Range")
          // A changed file answers 200 with all of it: never written.
          if let v = d["ifRange"] as? String { request.setValue(v, forHTTPHeaderField: "If-Range") }
          if let v = d["referer"] as? String { request.setValue(v, forHTTPHeaderField: "Referer") }
          if let v = d["userAgent"] as? String {
            request.setValue(v, forHTTPHeaderField: "User-Agent")
          }
          if let v = d["cookies"] as? String { request.setValue(v, forHTTPHeaderField: "Cookie") }
          send(request, description: "\(id):\(segment):\(start):\(end)")
          item.pending.append(segment)
        }
        if !item.pending.isEmpty { journal.items[id] = item }
      }
      save()
    }
  }

  /// Stops every task, waits until their last events landed, and returns
  /// the finished segment ids (the journal is then cleared).
  func takeBack(_ reply: @escaping ([Int64]) -> Void) {
    session.getAllTasks { [self] tasks in
      tasks.forEach { $0.cancel() }
      waitUntilIdle(tries: 40) {
        self.queue.addOperation {
          let done = self.journal.done
          self.journal = Journal(texts: self.journal.texts)
          self.save()
          DispatchQueue.main.async { reply(done) }
        }
      }
    }
  }

  /// One range: `description` is "id:segment:start:end".
  private func send(_ request: URLRequest, description: String) {
    let task = session.downloadTask(with: request)
    task.taskDescription = description
    let parts = description.split(separator: ":").compactMap { Int64($0) }
    if parts.count == 4 { task.countOfBytesClientExpectsToReceive = parts[3] - parts[2] + 1 }
    task.resume()
  }

  private func waitUntilIdle(tries: Int, then: @escaping () -> Void) {
    session.getAllTasks { tasks in
      if tasks.allSatisfy({ $0.state == .completed }) || tries == 0 {
        then()
      } else {
        DispatchQueue.global().asyncAfter(deadline: .now() + 0.05) {
          self.waitUntilIdle(tries: tries - 1, then: then)
        }
      }
    }
  }

  // MARK: URLSessionDownloadDelegate

  func urlSession(
    _ session: URLSession, downloadTask: URLSessionDownloadTask,
    didFinishDownloadingTo location: URL
  ) {
    let parts = (downloadTask.taskDescription ?? "").split(separator: ":").compactMap {
      Int64($0)
    }
    guard parts.count == 4, var item = journal.items[parts[0]] else { return }
    let (id, segment, start, end) = (parts[0], parts[1], parts[2], parts[3])
    guard !item.failed else { return }
    let response = downloadTask.response as? HTTPURLResponse
    let status = response?.statusCode ?? 0
    // Busy or briefly broken: the range stays for the engine, nothing
    // written, nothing failed.
    if status == 408 || status == 429 || status >= 500 {
      Self.log.info("range \(segment) of \(id): \(status), left for the app")
      return
    }
    let range = response.flatMap { Self.contentRange($0) }
    let matches = status == 206 && range?.start == start && range?.end == end
    let ok =
      matches
      && Self.write(location, into: item.path, at: start, length: end - start + 1, total: item.total)
    Self.log.info(
      "range \(segment) of \(id): \(status), \(matches ? (ok ? "written" : "not written") : "refused")")
    if ok {
      journal.done.append(segment)
      item.pending.removeAll { $0 == segment }
      journal.items[id] = item
      save()
      if item.pending.isEmpty { notify(id: id, item: item, failed: false) }
    } else {
      // Link expired, file changed, refused: the engine sorts it out when
      // the app is back; stop spending data on this download meanwhile.
      item.failed = true
      journal.items[id] = item
      save()
      session.getAllTasks { tasks in
        tasks.filter { $0.taskDescription?.hasPrefix("\(id):") == true }.forEach { $0.cancel() }
      }
      notify(id: id, item: item, failed: true)
    }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    // Cancelled (the app took it back) or a network error iOS gave up on:
    // the range stays for the engine.
    if let error, (error as? URLError)?.code != .cancelled {
      Self.log.info("range \(task.taskDescription ?? "", privacy: .public): \(error.localizedDescription)")
    }
  }

  func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
    DispatchQueue.main.async {
      self.eventsDone?()
      self.eventsDone = nil
    }
  }

  // MARK: Helpers

  /// `Content-Range: bytes 0-99/1000`.
  static func contentRange(_ r: HTTPURLResponse) -> (start: Int64, end: Int64)? {
    guard let v = r.value(forHTTPHeaderField: "Content-Range"),
      let bytes = v.split(separator: " ").last?.split(separator: "/").first
    else { return nil }
    let se = bytes.split(separator: "-").compactMap { Int64($0) }
    return se.count == 2 ? (se[0], se[1]) : nil
  }

  /// Copies the task's file into the download at `offset`, only into a
  /// file the engine already sized to `total`, and syncs it.
  static func write(_ source: URL, into path: String, at offset: Int64, length: Int64, total: Int64)
    -> Bool
  {
    guard let target = FilesChannel.document(path),
      let size = (try? FileManager.default.attributesOfItem(atPath: target.path))?[.size]
        as? NSNumber,
      size.int64Value == total, offset + length <= total,
      let input = try? FileHandle(forReadingFrom: source),
      let output = try? FileHandle(forWritingTo: target)
    else { return false }
    defer {
      try? input.close()
      try? output.close()
    }
    do {
      try output.seek(toOffset: UInt64(offset))
      var written: Int64 = 0
      while written < length {
        guard let chunk = try input.read(upToCount: 1 << 20), !chunk.isEmpty else { break }
        let take = min(Int64(chunk.count), length - written)
        try output.write(contentsOf: chunk.prefix(Int(take)))
        written += take
      }
      guard written == length else { return false }
      try output.synchronize()
      return true
    } catch {
      return false
    }
  }

  /// "Done" with Open, or "failed" with Retry; texts come from Dart.
  private func notify(id: Int64, item: Item, failed: Bool) {
    guard let texts = journal.texts else { return }
    let center = UNUserNotificationCenter.current()
    let content = UNMutableNotificationContent()
    content.title = (failed ? texts.failed : texts.done).replacingOccurrences(
      of: "{name}", with: item.name)
    content.sound = .default
    content.categoryIdentifier = failed ? "rafaga.failed" : "rafaga.done"
    content.userInfo = ["download": NSNumber(value: id)]
    center.add(UNNotificationRequest(identifier: "rafaga.download.\(id)", content: content, trigger: nil))
  }

  /// The notification actions, titled in the app's language.
  static func registerCategories(_ texts: Texts) {
    let open = UNNotificationAction(identifier: "open", title: texts.open, options: [.foreground])
    let retry = UNNotificationAction(identifier: "retry", title: texts.retry, options: [.foreground])
    UNUserNotificationCenter.current().setNotificationCategories([
      UNNotificationCategory(identifier: "rafaga.done", actions: [open], intentIdentifiers: []),
      UNNotificationCategory(identifier: "rafaga.failed", actions: [retry], intentIdentifiers: []),
    ])
  }
}
