import Flutter
import QuickLook
import UIKit
import UserNotifications

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    UNUserNotificationCenter.current().delegate = self
    // Reconnects to transfers still running from an earlier launch, so
    // their events arrive.
    _ = BackgroundTransfers.shared.session
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  override func application(
    _ application: UIApplication,
    handleEventsForBackgroundURLSession identifier: String,
    completionHandler: @escaping () -> Void
  ) {
    guard identifier == BackgroundTransfers.identifier else {
      super.application(
        application, handleEventsForBackgroundURLSession: identifier,
        completionHandler: completionHandler)
      return
    }
    BackgroundTransfers.shared.eventsDone = completionHandler
    _ = BackgroundTransfers.shared.session
  }

  override func userNotificationCenter(
    _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    AwayChannel.received(response)
    completionHandler()
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    if let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "RafagaFiles") {
      FilesChannel.register(with: registrar)
    }
    if let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "RafagaInbox") {
      // Links from the Share extension (`SharedInbox`), taken by Dart.
      let channel = FlutterMethodChannel(
        name: "rafaga/inbox", binaryMessenger: registrar.messenger())
      channel.setMethodCallHandler { call, result in
        call.method == "take" ? result(SharedInbox.take()) : result(FlutterMethodNotImplemented)
      }
    }
    if let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "RafagaAway") {
      AwayChannel.register(with: registrar)
    }
  }
}

/// `rafaga/files` on iOS: a downloaded file in the Files app, or in the
/// share sheet (AirDrop, Save to Photos, Open in…). Paths come from the
/// engine and must be inside the app's Documents folder.
final class FilesChannel: NSObject, FlutterPlugin {
  private weak var registrar: FlutterPluginRegistrar?

  static func register(with registrar: FlutterPluginRegistrar) {
    let channel = FlutterMethodChannel(
      name: "rafaga/files", binaryMessenger: registrar.messenger())
    let instance = FilesChannel()
    instance.registrar = registrar
    registrar.addMethodCallDelegate(instance, channel: channel)
  }

  func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    guard let args = call.arguments as? [String: Any],
      let path = args["path"] as? String,
      let url = Self.document(path)
    else {
      result(false)
      return
    }
    switch call.method {
    case "showInFiles":
      showInFiles(url, result)
    case "share":
      share(url, result)
    case "open":
      open(url, result)
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  /// Only files under Documents (what Files shows as On My iPhone › Ráfaga).
  static func document(_ path: String) -> URL? {
    guard
      let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
    else { return nil }
    let url = URL(fileURLWithPath: path).standardizedFileURL.resolvingSymlinksInPath()
    let root = docs.standardizedFileURL.resolvingSymlinksInPath().path
    return url.path.hasPrefix(root + "/") || url.path == root ? url : nil
  }

  /// Opens Files at the file's folder (`shareddocuments://` is how Files
  /// links to a folder on this iPhone).
  private func showInFiles(_ url: URL, _ result: @escaping FlutterResult) {
    var isDir: ObjCBool = false
    let exists = FileManager.default.fileExists(atPath: url.path, isDirectory: &isDir)
    let folder = exists && isDir.boolValue ? url : url.deletingLastPathComponent()
    var parts = URLComponents()
    parts.scheme = "shareddocuments"
    // The file system hands back decomposed accents ("Ra\u{301}faga");
    // Files finds the folder only in the composed form.
    parts.path = folder.path.precomposedStringWithCanonicalMapping
    guard let link = parts.url else {
      result(false)
      return
    }
    UIApplication.shared.open(link) { opened in result(opened) }
  }

  /// Quick Look: the file itself (video, PDF, image, archive contents),
  /// with the share button for "Open in…" when it can't show it.
  private var previewed: URL?

  private func open(_ url: URL, _ result: @escaping FlutterResult) {
    guard FileManager.default.fileExists(atPath: url.path),
      let host = registrar?.viewController
    else {
      result(false)
      return
    }
    previewed = url
    let preview = QLPreviewController()
    preview.dataSource = self
    var top = host
    while let shown = top.presentedViewController { top = shown }
    top.present(preview, animated: true)
    result(true)
  }

  private func share(_ url: URL, _ result: @escaping FlutterResult) {
    guard FileManager.default.fileExists(atPath: url.path),
      let host = registrar?.viewController
    else {
      result(false)
      return
    }
    let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
    // Required where the sheet is a popover (iPad, Mac).
    if let popover = sheet.popoverPresentationController {
      popover.sourceView = host.view
      popover.sourceRect = CGRect(
        x: host.view.bounds.midX, y: host.view.bounds.maxY, width: 0, height: 0)
      popover.permittedArrowDirections = []
    }
    var top = host
    while let shown = top.presentedViewController { top = shown }
    top.present(sheet, animated: true)
    result(true)
  }
}

extension FilesChannel: QLPreviewControllerDataSource {
  func numberOfPreviewItems(in controller: QLPreviewController) -> Int {
    previewed == nil ? 0 : 1
  }

  func previewController(_ controller: QLPreviewController, previewItemAt index: Int)
    -> QLPreviewItem
  {
    (previewed ?? URL(fileURLWithPath: "/")) as NSURL
  }
}

/// `rafaga/away` on iOS: leaving and coming back. Leaving hands the
/// running downloads to `BackgroundTransfers` and posts a notification
/// (texts from Dart, in the app's language); coming back takes them back
/// and removes it. Notification actions (Open, Retry) reach Dart through
/// `takeAction`.
final class AwayChannel: NSObject, FlutterPlugin {
  private static let id = "rafaga.away"
  static var shared: AwayChannel?

  private var channel: FlutterMethodChannel?
  /// The last notification action tapped, until Dart takes it (static: a
  /// tap can launch the app before the channel exists).
  private static var pendingAction: [String: Any]?
  /// Holds the app awake from leaving until Dart handed the downloads off.
  private var leavingTask = UIBackgroundTaskIdentifier.invalid

  static func register(with registrar: FlutterPluginRegistrar) {
    let channel = FlutterMethodChannel(
      name: "rafaga/away", binaryMessenger: registrar.messenger())
    let instance = AwayChannel()
    instance.channel = channel
    shared = instance
    registrar.addMethodCallDelegate(instance, channel: channel)
    NotificationCenter.default.addObserver(
      instance, selector: #selector(didEnterBackground),
      name: UIScene.didEnterBackgroundNotification, object: nil)
  }

  /// Dart's `onHide` runs after this returns, when iOS may already be
  /// suspending us: ask for time now, give it back in `leaving`.
  @objc private func didEnterBackground() {
    guard leavingTask == .invalid else { return }
    let app = UIApplication.shared
    leavingTask = app.beginBackgroundTask { [weak self] in self?.endLeaving() }
    DispatchQueue.main.asyncAfter(deadline: .now() + 10) { [weak self] in self?.endLeaving() }
  }

  private func endLeaving() {
    guard leavingTask != .invalid else { return }
    UIApplication.shared.endBackgroundTask(leavingTask)
    leavingTask = .invalid
  }

  /// A notification (or one of its actions) was tapped.
  static func received(_ response: UNNotificationResponse) {
    let info = response.notification.request.content.userInfo
    guard let id = info["download"] as? NSNumber else { return }
    let kind: String
    switch response.actionIdentifier {
    case "retry": kind = "retry"
    case "open": kind = "open"
    default:
      kind = response.notification.request.content.categoryIdentifier == "rafaga.failed"
        ? "retry" : "open"
    }
    pendingAction = ["kind": kind, "id": id]
    shared?.channel?.invokeMethod("action", arguments: nil)
  }

  func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    let center = UNUserNotificationCenter.current()
    switch call.method {
    case "ask":
      // iOS shows its prompt once; later calls answer at once.
      center.requestAuthorization(options: [.alert, .sound]) { _, _ in
        DispatchQueue.main.async { result(nil) }
      }
    case "leaving":
      let args = call.arguments as? [String: Any] ?? [:]
      var texts: BackgroundTransfers.Texts?
      if let t = args["texts"] as? [String: String], let done = t["done"],
        let failed = t["failed"], let open = t["open"], let retry = t["retry"]
      {
        texts = .init(done: done, failed: failed, open: open, retry: retry)
        BackgroundTransfers.registerCategories(texts!)
      }
      if let plan = args["plan"] as? [[String: Any]], !plan.isEmpty {
        BackgroundTransfers.shared.start(plan: plan, texts: texts)
      }
      guard let title = args["title"] as? String, let body = args["body"] as? String else {
        result(nil)
        endLeaving()
        return
      }
      let content = UNMutableNotificationContent()
      content.title = title
      content.body = body
      center.add(UNNotificationRequest(identifier: Self.id, content: content, trigger: nil)) {
        _ in
        DispatchQueue.main.async {
          result(nil)
          self.endLeaving()
        }
      }
    case "back":
      // Launched in the background for transfer events: leave them be.
      guard UIApplication.shared.applicationState != .background else {
        result(["active": false])
        return
      }
      center.removeDeliveredNotifications(withIdentifiers: [Self.id])
      center.removePendingNotificationRequests(withIdentifiers: [Self.id])
      BackgroundTransfers.shared.takeBack { done in
        result(["active": true, "done": done.map { NSNumber(value: $0) }])
      }
    case "takeAction":
      result(Self.pendingAction)
      Self.pendingAction = nil
    default:
      result(FlutterMethodNotImplemented)
    }
  }
}
