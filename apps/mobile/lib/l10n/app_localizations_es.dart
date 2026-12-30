// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Spanish Castilian (`es`).
class AppLocalizationsEs extends AppLocalizations {
  AppLocalizationsEs([String locale = 'es']) : super(locale);

  @override
  String get appTitle => 'Ráfaga';

  @override
  String get downloadsTitle => 'Descargas';

  @override
  String get emptyList =>
      'Aún no hay descargas. Pulsa + para añadir un enlace.';

  @override
  String get add => 'Añadir';

  @override
  String get addTitle => 'Añadir una descarga';

  @override
  String get linkLabel => 'Enlace';

  @override
  String get linkHint => 'https://…';

  @override
  String get invalidLink => 'Pega un único enlace http o https.';

  @override
  String get cancel => 'Cancelar';

  @override
  String get pause => 'Pausar';

  @override
  String get resume => 'Reanudar';

  @override
  String get remove => 'Quitar';

  @override
  String get removeAndDelete => 'Quitar y borrar el archivo';

  @override
  String get settings => 'Ajustes';

  @override
  String get statusQueued => 'En cola';

  @override
  String get statusDownloading => 'Descargando';

  @override
  String get statusPaused => 'En pausa';

  @override
  String get statusCompleted => 'Completada';

  @override
  String get statusFailed => 'Error';

  @override
  String perSecond(String speed) {
    return '$speed/s';
  }

  @override
  String get theme => 'Tema';

  @override
  String get themeSystem => 'Sistema';

  @override
  String get themeLight => 'Claro';

  @override
  String get themeDark => 'Oscuro';

  @override
  String get language => 'Idioma';

  @override
  String get languageSystem => 'Idioma del teléfono';

  @override
  String get connections => 'Conexiones por descarga';

  @override
  String get maxConcurrent => 'Descargas a la vez';

  @override
  String get navAll => 'Todas';

  @override
  String get navActive => 'Activas';

  @override
  String get navCompleted => 'Completadas';

  @override
  String get navFailed => 'Con error';

  @override
  String get emptyFilter => 'Aquí no hay nada.';

  @override
  String addFailed(String error) {
    return 'No se pudo añadir: $error';
  }

  @override
  String get wifiOnly => 'Solo con Wi-Fi';

  @override
  String get wifiOnlyHint =>
      'Espera a tener Wi-Fi en vez de usar datos móviles.';

  @override
  String get chargingOnly => 'Solo cargando';

  @override
  String get chargingOnlyHint => 'Espera a que el teléfono esté enchufado.';

  @override
  String get noSharedLink => 'No hay ningún enlace en lo que se compartió.';

  @override
  String get about => 'Acerca de Ráfaga';

  @override
  String get aboutTagline => 'Gestor de descargas libre y de código abierto.';

  @override
  String get developer => 'Desarrollador';

  @override
  String get website => 'Sitio web';

  @override
  String get contact => 'Contacto';

  @override
  String get sourceCode => 'Código fuente';

  @override
  String get reportProblem => 'Informar de un problema';

  @override
  String get openSourceLicenses => 'Licencias de código abierto';

  @override
  String get licenseNotice =>
      'Software libre bajo la licencia GPL-3.0 o posterior.';

  @override
  String get linkFailed => 'No se pudo abrir el enlace.';

  @override
  String versionLabel(String version) {
    return 'Versión $version';
  }

  @override
  String get summaryIdle => 'Nada descargando';

  @override
  String summaryLine(int active, int queued, int connections) {
    return '$active descargando · $queued en cola · $connections conexiones';
  }

  @override
  String get sectionAppearance => 'Apariencia';

  @override
  String get sectionDownloads => 'Descargas';

  @override
  String get sectionNetwork => 'Red';

  @override
  String get sectionInfo => 'Información';

  @override
  String get detailsTitle => 'Detalle';

  @override
  String timeLeft(String eta) {
    return 'quedan $eta';
  }

  @override
  String get connectionsLabel => 'Conexiones';

  @override
  String segmentsSummary(int count) {
    return '$count partes';
  }

  @override
  String get downloadedLabel => 'Descargado';

  @override
  String get serverLabel => 'Servidor';

  @override
  String get savedInLabel => 'Guardado en';

  @override
  String get savedInValue => 'Descargas/Ráfaga';

  @override
  String get copyLink => 'Copiar enlace';

  @override
  String get linkCopied => 'Enlace copiado';

  @override
  String get batteryTitle => 'Descargas en segundo plano';

  @override
  String get batteryIntro =>
      'Algunos móviles detienen las apps en segundo plano para ahorrar batería, y eso pausa las descargas con la pantalla apagada. Estos pasos mantienen Ráfaga funcionando.';

  @override
  String get batteryExempt =>
      'Android deja que Ráfaga funcione en segundo plano.';

  @override
  String get batteryNotExempt =>
      'Android puede pausar Ráfaga para ahorrar batería.';

  @override
  String get batteryOpen => 'Quitar la restricción de batería';

  @override
  String get batteryAppInfo => 'Abrir información de la app';

  @override
  String get batteryYourPhone => 'Tu móvil';

  @override
  String get batteryMore => 'Más ayuda para esta marca';

  @override
  String get batteryCantOpen =>
      'Este móvil no tiene esa pantalla. Búscala en Ajustes › Aplicaciones › Ráfaga.';

  @override
  String get brandXiaomi => 'Xiaomi, Redmi y POCO';

  @override
  String get brandSamsung => 'Samsung';

  @override
  String get brandHuawei => 'Huawei y Honor';

  @override
  String get brandOther => 'Otros móviles';

  @override
  String get stepsXiaomi =>
      '1. Abre la información de la app › Ahorro de batería › Sin restricciones.\n2. Activa Inicio automático.\n3. En las apps recientes, desliza Ráfaga hacia abajo para bloquearla.';

  @override
  String get stepsSamsung =>
      '1. Abre la información de la app › Batería › Sin restricciones.\n2. Ajustes › Batería › Límites de uso en segundo plano: comprueba que Ráfaga no esté en Apps inactivas ni en Apps en suspensión profunda.';

  @override
  String get stepsHuawei =>
      '1. Ajustes › Batería › Inicio de aplicaciones › Ráfaga.\n2. Desactiva Gestionar automáticamente.\n3. Activa Inicio automático, Inicio secundario y Ejecutar en segundo plano.';

  @override
  String get stepsOther =>
      '1. Abre la información de la app › Batería › Sin restricciones.\n2. Si tu móvil tiene ahorro de batería, añade Ráfaga a sus excepciones.';

  @override
  String get notifications => 'Notificaciones';

  @override
  String get notificationsEmpty =>
      'Nada por ahora. Aquí aparecen las descargas terminadas y las que fallan.';

  @override
  String get clearAll => 'Borrar';

  @override
  String get retry => 'Reintentar';

  @override
  String get noticeCompleted => 'Descarga completada';

  @override
  String get noticeFailed => 'La descarga falló';

  @override
  String get noticeLinkExpired => 'El enlace caducó, hace falta uno nuevo';

  @override
  String get noticeFileChanged => 'El archivo cambió en el servidor';

  @override
  String get noticeChecksumMismatch => 'La suma de verificación no coincide';

  @override
  String get noticeLowDiskSpace => 'Poco espacio (descarga en pausa)';

  @override
  String get noticeWaiting => 'Esperando a la red…';

  @override
  String get noticeRestored => 'Red restablecida, la descarga continúa';

  @override
  String get noticeQueueFinished => 'Terminaron todas las descargas';

  @override
  String get noticeDataCap => 'Tope de datos alcanzado';

  @override
  String noticeQueueSummary(int completed, int failed) {
    String _temp0 = intl.Intl.pluralLogic(
      completed,
      locale: localeName,
      other: '$completed completadas',
      one: '1 completada',
    );
    return '$_temp0, $failed con error';
  }

  @override
  String get sharedFromApp => 'Compartido desde otra app';

  @override
  String get kindDisk => 'Imagen de disco';

  @override
  String get kindVideo => 'Vídeo';

  @override
  String get kindAudio => 'Audio';

  @override
  String get kindArchive => 'Archivo comprimido';

  @override
  String get kindImage => 'Imagen';

  @override
  String get kindApp => 'App de Android';

  @override
  String get kindDocument => 'Documento';

  @override
  String get kindOther => 'Archivo';

  @override
  String get download => 'Descargar';

  @override
  String get savedInValueIos => 'En mi iPhone › Ráfaga';

  @override
  String get sectionBackup => 'Copia de seguridad';

  @override
  String get exportBackup => 'Exportar ajustes y cola';

  @override
  String get exportBackupHint =>
      'Descargas sin terminar y ajustes, sin cookies';

  @override
  String get importBackup => 'Importar ajustes y cola';

  @override
  String get importBackupHint => 'Desde un archivo exportado por Ráfaga';

  @override
  String get backupSaved => 'Copia guardada';

  @override
  String get backupFailed => 'No se pudo guardar o leer el archivo';

  @override
  String get backupInvalid => 'Ese archivo no es una copia de Ráfaga';

  @override
  String backupImported(int added, int skipped) {
    String _temp0 = intl.Intl.pluralLogic(
      added,
      locale: localeName,
      other: '$added descargas añadidas',
      one: '1 descarga añadida',
    );
    return '$_temp0, $skipped ya estaban';
  }

  @override
  String get checkUpdates => 'Buscar actualizaciones';

  @override
  String get checkingUpdates => 'Buscando…';

  @override
  String get upToDate => 'Tienes la última versión';

  @override
  String get updateCheckFailed => 'No se pudo consultar GitHub';

  @override
  String updateAvailableTitle(String version) {
    return 'Ráfaga $version está disponible';
  }

  @override
  String updateAvailableBody(String size) {
    return 'Se descargan $size y se instala sobre esta. Tus descargas y ajustes se conservan.';
  }

  @override
  String get updateNotes => 'Novedades';

  @override
  String get updateLater => 'Más tarde';

  @override
  String get updateInstall => 'Actualizar';

  @override
  String updateDownloading(int percent) {
    return 'Descargando la actualización… $percent %';
  }

  @override
  String get updateNeedsPermission =>
      'Permite que Ráfaga instale apps y vuelve a tocar Actualizar';

  @override
  String get updateInvalid =>
      'La descarga no es una actualización válida; no se instaló nada';

  @override
  String get updateDownloadFailed => 'No se pudo descargar la actualización';

  @override
  String get welcomeTitle => 'Ráfaga en iPhone';

  @override
  String get welcomeIntro =>
      'Casi todo funciona igual que en Android y en el ordenador. Esto es lo que cambia:';

  @override
  String get welcomeSpeedTitle => 'Máxima velocidad con la app abierta';

  @override
  String get welcomeSpeedBody =>
      'Hasta 16 conexiones por archivo mientras Ráfaga está en pantalla.';

  @override
  String get welcomeAwayTitle => 'Al salir, sigue en segundo plano';

  @override
  String get welcomeAwayBody =>
      'iOS se encarga de seguir descargando, más despacio y cuando el sistema lo decide. Al volver, Ráfaga continúa a toda velocidad.';

  @override
  String get welcomeTorrentsTitle => 'Sin torrents';

  @override
  String get welcomeTorrentsBody =>
      'Apple no admite apps de torrents en la App Store. Los tienes en Ráfaga para Android y para ordenador.';

  @override
  String get welcomeFilesTitle => 'Tus archivos, en la app Archivos';

  @override
  String get welcomeFilesBody =>
      'En mi iPhone › Ráfaga, en lugar de una carpeta Descargas común.';

  @override
  String get welcomeStart => 'Empezar';

  @override
  String get welcomeAgainHint => 'Puedes volver a verlo en Ajustes.';

  @override
  String get showInFiles => 'Mostrar en Archivos';

  @override
  String get shareFile => 'Compartir';

  @override
  String get filesCantOpen => 'No se pudo abrir Archivos.';

  @override
  String get shareCantOpen => 'No se pudo compartir el archivo.';

  @override
  String get sectionFiles => 'Archivos';

  @override
  String get openFolderInFiles => 'Abrir carpeta en Archivos';

  @override
  String get filesHint =>
      'Tus descargas están en Archivos › En mi iPhone › Ráfaga.';

  @override
  String get welcomeSettingsTile => 'Qué cambia en iPhone';

  @override
  String get awayTitle => 'Tus descargas te esperan';

  @override
  String awayBody(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count descargas siguen cuando vuelvas a abrir Ráfaga.',
      one: '$name sigue cuando vuelvas a abrir Ráfaga.',
    );
    return '$_temp0';
  }

  @override
  String backBanner(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'Mientras estabas fuera, iOS pausó $count descargas. Ya siguen descargando.',
      one: 'Mientras estabas fuera, iOS pausó $name. Ya sigue descargando.',
    );
    return '$_temp0';
  }

  @override
  String get backBannerWhy => '¿Por qué?';

  @override
  String get closeNotice => 'Cerrar aviso';

  @override
  String get navCompletedShort => 'Listas';

  @override
  String get navFailedShort => 'Fallidas';

  @override
  String get swipeHint =>
      'Desliza una descarga hacia la izquierda para pausarla o quitarla.';

  @override
  String get openFile => 'Abrir';

  @override
  String get stepLess => 'Menos';

  @override
  String get stepMore => 'Más';

  @override
  String get bgLeaveTitle => 'Ráfaga sigue descargando';

  @override
  String bgLeaveBody(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count descargas siguen en segundo plano, más despacio. Abre Ráfaga para ir a toda velocidad.',
      one:
          '$name sigue en segundo plano, más despacio. Abre Ráfaga para ir a toda velocidad.',
    );
    return '$_temp0';
  }

  @override
  String bgDone(String name) {
    return '$name se descargó';
  }

  @override
  String bgFailed(String name) {
    return 'No se pudo terminar $name';
  }

  @override
  String get bgOpen => 'Abrir';

  @override
  String get bgRetry => 'Reintentar';

  @override
  String bgBackBanner(int count, String name, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'Mientras estabas fuera, iOS siguió descargando $count descargas ($size). Ya van a toda velocidad.',
      one:
          'Mientras estabas fuera, iOS siguió descargando $name ($size). Ya va a toda velocidad.',
    );
    return '$_temp0';
  }

  @override
  String get bgRowState => 'Continúa en segundo plano';

  @override
  String get bgSheetTitle => 'Tus descargas siguen aunque salgas';

  @override
  String get bgSheetOpen =>
      'Con Ráfaga abierta, cada archivo usa hasta 16 conexiones: la máxima velocidad.';

  @override
  String get bgSheetAway =>
      'Al salir o bloquear el iPhone, iOS se encarga de seguir descargando, más despacio y cuando el sistema lo decide.';

  @override
  String get bgSheetBack =>
      'Al volver, Ráfaga continúa desde donde iba, otra vez a toda velocidad.';

  @override
  String get bgSheetOk => 'Entendido';

  @override
  String sharedAdded(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count descargas añadidas desde Compartir',
      one: 'Añadida desde Compartir: $name',
    );
    return '$_temp0';
  }

  @override
  String sharedAddFailed(String link) {
    return 'No se pudo añadir $link';
  }

  @override
  String versionFor(String version, String platform) {
    return 'Versión $version para $platform';
  }

  @override
  String get developerRole => 'Creador y desarrollador de Ráfaga';

  @override
  String get project => 'Proyecto';

  @override
  String get privacy => 'Privacidad';

  @override
  String get privacySummary =>
      'Sin cuentas, anuncios, analíticas ni telemetría. Tus descargas, enlaces y ajustes se quedan en tu teléfono, y las cookies de una descarga se borran al terminarla. Ráfaga solo se conecta a los sitios de los que descargas.';

  @override
  String get privacyUpdates =>
      'Al buscar actualizaciones consulta GitHub, sin enviar ningún identificador.';

  @override
  String get privacyPolicy => 'Política de privacidad completa';

  @override
  String get madeWith => 'Hecho con Rust y Flutter.';
}
