import 'package:flutter/services.dart';

const _channel = MethodChannel('rafaga/background');

/// Phone makers that stop background apps harder than stock Android.
enum PhoneBrand { xiaomi, samsung, huawei, other }

/// `xiaomi`, `redmi` and `poco` share MIUI/HyperOS; Honor shares Huawei's
/// battery manager on older phones.
PhoneBrand brandOf(String manufacturer) => switch (manufacturer.toLowerCase()) {
  'xiaomi' || 'redmi' || 'poco' => PhoneBrand.xiaomi,
  'samsung' => PhoneBrand.samsung,
  'huawei' || 'honor' => PhoneBrand.huawei,
  _ => PhoneBrand.other,
};

/// Whether Android exempts Ráfaga from battery optimisation, and the brand.
/// Null off Android (tests).
Future<({bool exempt, PhoneBrand brand})?> batteryStatus() async {
  try {
    final m = await _channel.invokeMapMethod<String, Object?>('battery');
    if (m == null) return null;
    return (
      exempt: m['exempt'] == true,
      brand: brandOf('${m['manufacturer'] ?? ''}'),
    );
  } on MissingPluginException {
    return null;
  } on PlatformException {
    return null;
  }
}

/// Opens Android's battery optimisation list; false if the phone has none.
Future<bool> openBatterySettings() => _open('openBatterySettings');

/// Opens Ráfaga's App info page (battery, autostart).
Future<bool> openAppSettings() => _open('openAppSettings');

Future<bool> _open(String method) async {
  try {
    return await _channel.invokeMethod<bool>(method) ?? false;
  } on MissingPluginException {
    return false;
  } on PlatformException {
    return false;
  }
}
