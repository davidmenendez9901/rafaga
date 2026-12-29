import 'package:material_ui/material_ui.dart';

/// Ráfaga's design tokens, shared with the desktop app
/// (`apps/desktop/src/tokens.css`). Change a colour there and here together:
/// both apps should look like one product.
///
/// Sizes differ on purpose: the desktop uses 11–15 px for a dense mouse UI;
/// phones need larger text and 48 dp touch targets, so the type scale and
/// row height are mobile values with the same proportions.
@immutable
class RafagaColors extends ThemeExtension<RafagaColors> {
  const RafagaColors({
    required this.bg,
    required this.bgPage,
    required this.bgSidebar,
    required this.bgElevated,
    required this.bgSelected,
    required this.border,
    required this.text,
    required this.textMuted,
    required this.accent,
    required this.accentText,
    required this.success,
    required this.warning,
    required this.danger,
    required this.track,
  });

  final Color bg;

  /// Behind the cards (redesign 2026-12-29): a step darker than [bg].
  final Color bgPage;

  /// Toolbars and the filter bar (the desktop sidebar's colour).
  final Color bgSidebar;
  final Color bgElevated;
  final Color bgSelected;
  final Color border;
  final Color text;
  final Color textMuted;
  final Color accent;
  final Color accentText;
  final Color success;
  final Color warning;
  final Color danger;

  /// Empty part of progress bars and the segment map.
  final Color track;

  static const light = RafagaColors(
    bg: Color(0xFFFFFFFF),
    bgPage: Color(0xFFF6F6F8),
    bgSidebar: Color(0xFFF4F4F6),
    bgElevated: Color(0xFFFFFFFF),
    bgSelected: Color(0x1F2563EB), // accent at 12 %
    border: Color(0x1A000000), // black at 10 %
    text: Color(0xFF1D1D1F),
    textMuted: Color(0xFF6E6E73),
    accent: Color(0xFF2563EB),
    accentText: Color(0xFFFFFFFF),
    success: Color(0xFF16A34A),
    warning: Color(0xFFD97706),
    danger: Color(0xFFDC2626),
    track: Color(0x14000000), // black at 8 %
  );

  static const dark = RafagaColors(
    bg: Color(0xFF1E1E20),
    bgPage: Color(0xFF161618),
    bgSidebar: Color(0xFF252528),
    bgElevated: Color(0xFF232326),
    bgSelected: Color(0x2E60A5FA), // accent at 18 %
    border: Color(0x1AFFFFFF), // white at 10 %
    text: Color(0xFFF5F5F7),
    textMuted: Color(0xFFA1A1A6),
    accent: Color(0xFF60A5FA),
    accentText: Color(0xFF0B1220),
    success: Color(0xFF4ADE80),
    warning: Color(0xFFFBBF24),
    danger: Color(0xFFF87171),
    track: Color(0x1AFFFFFF), // white at 10 %
  );

  @override
  RafagaColors copyWith() => this;

  @override
  RafagaColors lerp(RafagaColors? other, double t) {
    if (other == null) return this;
    Color l(Color a, Color b) => Color.lerp(a, b, t)!;
    return RafagaColors(
      bg: l(bg, other.bg),
      bgPage: l(bgPage, other.bgPage),
      bgSidebar: l(bgSidebar, other.bgSidebar),
      bgElevated: l(bgElevated, other.bgElevated),
      bgSelected: l(bgSelected, other.bgSelected),
      border: l(border, other.border),
      text: l(text, other.text),
      textMuted: l(textMuted, other.textMuted),
      accent: l(accent, other.accent),
      accentText: l(accentText, other.accentText),
      success: l(success, other.success),
      warning: l(warning, other.warning),
      danger: l(danger, other.danger),
      track: l(track, other.track),
    );
  }
}

/// Spacing scale (desktop `--space-1`…`--space-5`).
abstract final class Space {
  static const s1 = 4.0;
  static const s2 = 8.0;
  static const s3 = 12.0;
  static const s4 = 16.0;
  static const s5 = 24.0;
}

/// Corner radii (desktop `--radius-sm/md/lg`).
abstract final class Radii {
  static const sm = 4.0;
  static const md = 8.0;
  static const lg = 12.0;
}

/// Type scale: the desktop's xs/sm/md/lg, enlarged for phones.
abstract final class TextSize {
  static const xs = 12.0;
  static const sm = 13.0;
  static const md = 15.0;
  static const lg = 17.0;
}

/// Progress bar height, the same 4 px as the desktop rows.
const progressHeight = 4.0;

/// Short UI transitions (desktop `--transition`: 120 ms ease-out).
const quick = Duration(milliseconds: 120);

extension RafagaTheme on BuildContext {
  /// The app's colours; outside the app's theme (a bare test MaterialApp),
  /// the light or dark set by brightness.
  RafagaColors get colors {
    final theme = Theme.of(this);
    return theme.extension<RafagaColors>() ??
        (theme.brightness == Brightness.dark
            ? RafagaColors.dark
            : RafagaColors.light);
  }
}

/// The app's [ThemeData], built from the tokens rather than a Material seed
/// colour, so surfaces stay neutral like the desktop app.
ThemeData buildTheme(Brightness brightness) {
  final c = brightness == Brightness.dark
      ? RafagaColors.dark
      : RafagaColors.light;
  final scheme = ColorScheme(
    brightness: brightness,
    primary: c.accent,
    onPrimary: c.accentText,
    secondary: c.accent,
    onSecondary: c.accentText,
    // Tonal buttons: the desktop's selected-row tint.
    secondaryContainer: c.bgSelected,
    onSecondaryContainer: c.accent,
    error: c.danger,
    onError: const Color(0xFFFFFFFF),
    surface: c.bg,
    onSurface: c.text,
    onSurfaceVariant: c.textMuted,
    surfaceContainerLowest: c.bg,
    surfaceContainerLow: c.bgSidebar,
    surfaceContainer: c.bgSidebar,
    surfaceContainerHigh: c.bgElevated,
    surfaceContainerHighest: c.bgElevated,
    outline: c.border,
    outlineVariant: c.border,
    surfaceTint: const Color(0x00000000),
  );
  final base = ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    brightness: brightness,
  );
  OutlinedBorder rounded(double r) =>
      RoundedRectangleBorder(borderRadius: BorderRadius.circular(r));
  return base.copyWith(
    extensions: [c],
    scaffoldBackgroundColor: c.bgPage,
    textTheme: base.textTheme.apply(bodyColor: c.text, displayColor: c.text),
    appBarTheme: AppBarTheme(
      // Redesign: the bar is the page, with a large bold title.
      backgroundColor: c.bgPage,
      foregroundColor: c.text,
      elevation: 0,
      scrolledUnderElevation: 0,
      centerTitle: false,
      titleTextStyle: TextStyle(
        color: c.text,
        fontSize: 28,
        fontWeight: FontWeight.w700,
        letterSpacing: -0.5,
      ),
    ),
    dividerTheme: DividerThemeData(color: c.border, thickness: 1, space: 1),
    progressIndicatorTheme: ProgressIndicatorThemeData(
      color: c.accent,
      linearTrackColor: c.track,
      linearMinHeight: progressHeight,
    ),
    floatingActionButtonTheme: FloatingActionButtonThemeData(
      backgroundColor: c.accent,
      foregroundColor: c.accentText,
      elevation: 2,
      shape: rounded(Radii.lg),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        backgroundColor: c.accent,
        foregroundColor: c.accentText,
        shape: rounded(Radii.md),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        foregroundColor: c.text,
        side: BorderSide(color: c.border),
        shape: rounded(Radii.md),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        foregroundColor: c.text,
        shape: rounded(Radii.md),
      ),
    ),
    iconButtonTheme: IconButtonThemeData(
      style: IconButton.styleFrom(foregroundColor: c.textMuted),
    ),
    bottomSheetTheme: BottomSheetThemeData(
      backgroundColor: c.bgElevated,
      surfaceTintColor: const Color(0x00000000),
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(Radii.lg)),
      ),
    ),
    popupMenuTheme: PopupMenuThemeData(
      color: c.bgElevated,
      surfaceTintColor: const Color(0x00000000),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(Radii.md),
        side: BorderSide(color: c.border),
      ),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: c.bg,
      isDense: true,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(Radii.md),
        borderSide: BorderSide(color: c.border),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(Radii.md),
        borderSide: BorderSide(color: c.border),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(Radii.md),
        borderSide: BorderSide(color: c.accent, width: 1.5),
      ),
    ),
    chipTheme: ChipThemeData(
      backgroundColor: c.bg,
      selectedColor: c.bgSelected,
      side: BorderSide(color: c.border),
      shape: rounded(Radii.md),
      labelStyle: TextStyle(color: c.text, fontSize: TextSize.sm),
      showCheckmark: false,
    ),
    listTileTheme: ListTileThemeData(
      iconColor: c.textMuted,
      subtitleTextStyle: TextStyle(color: c.textMuted, fontSize: TextSize.sm),
    ),
    switchTheme: SwitchThemeData(
      trackColor: WidgetStateProperty.resolveWith(
        (s) => s.contains(WidgetState.selected) ? c.accent : c.track,
      ),
    ),
    sliderTheme: SliderThemeData(
      activeTrackColor: c.accent,
      inactiveTrackColor: c.track,
      thumbColor: c.accent,
    ),
  );
}
