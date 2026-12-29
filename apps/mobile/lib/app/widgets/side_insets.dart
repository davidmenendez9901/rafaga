import 'package:material_ui/material_ui.dart';

/// Keeps a screen's body clear of side insets: the camera column on the
/// iPhone Duo's closed screen (right only), the notch in landscape, Android
/// cutouts. App bars handle their own; bodies are not padded on the sides
/// by Scaffold. Per body, not around the Navigator, so sheets and their
/// scrim still cover the whole screen.
class SideInsets extends StatelessWidget {
  const SideInsets({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) =>
      SafeArea(top: false, bottom: false, child: child);
}
