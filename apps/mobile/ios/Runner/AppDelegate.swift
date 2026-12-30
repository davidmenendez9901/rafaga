import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    if let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "RafagaFiles") {
      FilesChannel.register(with: registrar)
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
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  /// Only files under Documents (what Files shows as On My iPhone › Ráfaga).
  private static func document(_ path: String) -> URL? {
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
