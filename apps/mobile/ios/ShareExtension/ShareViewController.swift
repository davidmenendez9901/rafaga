import UIKit
import UniformTypeIdentifiers

/// "Share → Ráfaga" from Safari or any app: the compact add sheet (the
/// canvas's iOSShare). The link goes to the app through `SharedInbox`; the
/// extension downloads nothing itself (iOS gives it seconds, not minutes).
final class ShareViewController: UIViewController {
  private let nameLabel = UILabel()
  private let detailLabel = UILabel()
  private let footnote = UILabel()
  private var download: UIBarButtonItem!
  private var link: URL?

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemGroupedBackground
    buildViews()
    Task { await load() }
  }

  // MARK: Views

  private func buildViews() {
    let bar = UINavigationBar()
    bar.translatesAutoresizingMaskIntoConstraints = false
    let item = UINavigationItem(title: "Ráfaga")
    item.leftBarButtonItem = UIBarButtonItem(
      title: Texts.cancel, style: .plain, target: self, action: #selector(cancel))
    download = UIBarButtonItem(
      title: Texts.download, style: .done, target: self, action: #selector(add))
    download.isEnabled = false
    item.rightBarButtonItem = download
    bar.items = [item]
    let appearance = UINavigationBarAppearance()
    appearance.configureWithOpaqueBackground()
    appearance.backgroundColor = .systemGroupedBackground
    appearance.shadowColor = .clear
    bar.standardAppearance = appearance

    // The file: icon, name, size · host.
    let icon = UIImageView(image: UIImage(systemName: "arrow.down.doc.fill"))
    icon.tintColor = .systemBlue
    icon.contentMode = .scaleAspectFit
    icon.setContentHuggingPriority(.required, for: .horizontal)
    NSLayoutConstraint.activate([
      icon.widthAnchor.constraint(equalToConstant: 34),
      icon.heightAnchor.constraint(equalToConstant: 34),
    ])
    nameLabel.font = .preferredFont(forTextStyle: .headline)
    nameLabel.adjustsFontForContentSizeCategory = true
    nameLabel.numberOfLines = 2
    nameLabel.lineBreakMode = .byTruncatingMiddle
    nameLabel.text = "…"
    detailLabel.font = .preferredFont(forTextStyle: .subheadline)
    detailLabel.adjustsFontForContentSizeCategory = true
    detailLabel.textColor = .secondaryLabel
    detailLabel.numberOfLines = 1
    let texts = UIStackView(arrangedSubviews: [nameLabel, detailLabel])
    texts.axis = .vertical
    texts.spacing = 2
    let file = UIStackView(arrangedSubviews: [icon, texts])
    file.spacing = 12
    file.alignment = .center

    // Where it is saved.
    let whereTitle = UILabel()
    whereTitle.text = Texts.saveIn
    whereTitle.font = .preferredFont(forTextStyle: .body)
    whereTitle.adjustsFontForContentSizeCategory = true
    let whereValue = UILabel()
    whereValue.text = Texts.folder
    whereValue.font = .preferredFont(forTextStyle: .body)
    whereValue.adjustsFontForContentSizeCategory = true
    whereValue.textColor = .secondaryLabel
    whereValue.textAlignment = .right
    let whereRow = UIStackView(arrangedSubviews: [whereTitle, whereValue])
    whereRow.spacing = 12

    footnote.text = Texts.footnote
    footnote.font = .preferredFont(forTextStyle: .footnote)
    footnote.adjustsFontForContentSizeCategory = true
    footnote.textColor = .secondaryLabel
    footnote.numberOfLines = 0

    let stack = UIStackView(arrangedSubviews: [card(file), card(whereRow), footnote])
    stack.axis = .vertical
    stack.spacing = 16
    stack.setCustomSpacing(8, after: stack.arrangedSubviews[1])
    stack.translatesAutoresizingMaskIntoConstraints = false

    view.addSubview(bar)
    view.addSubview(stack)
    let margins = view.layoutMarginsGuide
    NSLayoutConstraint.activate([
      bar.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
      bar.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      bar.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      stack.topAnchor.constraint(equalTo: bar.bottomAnchor, constant: 16),
      stack.leadingAnchor.constraint(equalTo: margins.leadingAnchor),
      stack.trailingAnchor.constraint(equalTo: margins.trailingAnchor),
    ])
  }

  /// A rounded white group, as in Settings.
  private func card(_ content: UIView) -> UIView {
    let box = UIView()
    box.backgroundColor = .secondarySystemGroupedBackground
    box.layer.cornerRadius = 12
    box.layer.cornerCurve = .continuous
    content.translatesAutoresizingMaskIntoConstraints = false
    box.addSubview(content)
    NSLayoutConstraint.activate([
      content.topAnchor.constraint(equalTo: box.topAnchor, constant: 12),
      content.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -12),
      content.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 16),
      content.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -16),
    ])
    return box
  }

  // MARK: The link

  @MainActor
  private func load() async {
    guard let url = await sharedLink() else {
      nameLabel.text = Texts.noLink
      detailLabel.text = nil
      return
    }
    link = url
    nameLabel.text = Self.name(of: url)
    detailLabel.text = url.host
    download.isEnabled = true
    // Name and size from the server, when it answers quickly.
    if let (name, size) = await Self.probe(url) {
      if let name { nameLabel.text = name }
      let host = url.host ?? ""
      detailLabel.text =
        size.map { "\(ByteCountFormatter.string(fromByteCount: $0, countStyle: .file)) · \(host)" }
        ?? host
    }
  }

  /// The first http(s) link among what was shared: a URL, or one inside
  /// text ("Mira esto: https://…").
  private func sharedLink() async -> URL? {
    let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? [])
      .flatMap { $0.attachments ?? [] }
    for p in providers where p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
      if let url = try? await p.loadItem(forTypeIdentifier: UTType.url.identifier) as? URL,
        Self.isWeb(url)
      {
        return url
      }
    }
    for p in providers where p.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
      if let text = try? await p.loadItem(forTypeIdentifier: UTType.plainText.identifier)
        as? String, let url = Self.firstLink(in: text)
      {
        return url
      }
    }
    return nil
  }

  static func isWeb(_ url: URL) -> Bool {
    ["http", "https"].contains(url.scheme?.lowercased() ?? "")
  }

  static func firstLink(in text: String) -> URL? {
    let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    let range = NSRange(text.startIndex..., in: text)
    return detector?.matches(in: text, range: range).compactMap(\.url).first(where: isWeb)
  }

  static func name(of url: URL) -> String {
    let last = url.lastPathComponent
    return last.isEmpty || last == "/" ? (url.host ?? url.absoluteString) : last
  }

  /// HEAD: the file's name (Content-Disposition) and size, or nil.
  static func probe(_ url: URL) async -> (String?, Int64?)? {
    var request = URLRequest(url: url, timeoutInterval: 6)
    request.httpMethod = "HEAD"
    let session = URLSession(configuration: .ephemeral)
    defer { session.finishTasksAndInvalidate() }
    guard let (_, response) = try? await session.data(for: request),
      let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode)
    else { return nil }
    let size = http.expectedContentLength > 0 ? http.expectedContentLength : nil
    let name = http.value(forHTTPHeaderField: "Content-Disposition") != nil
      ? http.suggestedFilename : nil
    return (name, size)
  }

  // MARK: Actions

  @objc private func cancel() {
    extensionContext?.cancelRequest(
      withError: NSError(domain: NSCocoaErrorDomain, code: NSUserCancelledError))
  }

  @objc private func add() {
    guard let link, SharedInbox.put(link) else {
      footnote.text = Texts.failed
      footnote.textColor = .systemRed
      return
    }
    extensionContext?.completeRequest(returningItems: nil)
  }
}

/// The sheet's words, in the phone's language (Spanish or English, as the app).
private enum Texts {
  static let spanish = Locale.preferredLanguages.first?.hasPrefix("es") ?? false
  static let cancel = spanish ? "Cancelar" : "Cancel"
  static let download = spanish ? "Descargar" : "Download"
  static let saveIn = spanish ? "Guardar en" : "Save to"
  static let folder = spanish ? "En mi iPhone › Ráfaga" : "On My iPhone › Ráfaga"
  static let footnote =
    spanish
    ? "La descarga se añade a Ráfaga y empieza al abrir la app, a la máxima velocidad."
    : "The download is added to Ráfaga and starts when you open the app, at full speed."
  static let noLink =
    spanish ? "No hay ningún enlace http o https que descargar." : "There is no http or https link to download."
  static let failed =
    spanish ? "No se pudo pasar el enlace a Ráfaga." : "Couldn't hand the link to Ráfaga."
}
