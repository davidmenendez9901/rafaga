import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:material_ui/material_ui.dart';

import '../../../app/theme/tokens.dart';

/// One button behind a row (iOS swipe actions).
class SwipeAction {
  const SwipeAction({
    required this.label,
    required this.icon,
    required this.color,
    required this.onPressed,
  });

  final String label;
  final IconData icon;
  final Color color;
  final VoidCallback onPressed;
}

/// A row that slides left to show [actions] behind it, as iOS lists do.
/// A quick flick is enough; a tap on the row while open closes it. Screen
/// readers get the actions as custom actions on the row.
class SwipeActions extends StatefulWidget {
  const SwipeActions({super.key, required this.actions, required this.child});

  final List<SwipeAction> actions;
  final Widget child;

  static const actionWidth = 74.0;

  @override
  State<SwipeActions> createState() => _SwipeActionsState();
}

class _SwipeActionsState extends State<SwipeActions>
    with SingleTickerProviderStateMixin {
  late final _open = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 220),
  );

  double get _width => SwipeActions.actionWidth * widget.actions.length;

  @override
  void dispose() {
    _open.dispose();
    super.dispose();
  }

  void _drag(DragUpdateDetails d) {
    _open.value -= d.primaryDelta! / _width;
  }

  void _release(DragEndDetails d) {
    final v = d.primaryVelocity ?? 0;
    // A flick decides by its direction; a slow drag by how far it went.
    final open = v.abs() > 300 ? v < 0 : _open.value > 0.5;
    _settle(open);
  }

  void _settle(bool open) =>
      _open.animateTo(open ? 1 : 0, curve: const Cubic(0.23, 1, 0.32, 1));

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      customSemanticsActions: {
        for (final a in widget.actions)
          CustomSemanticsAction(label: a.label): a.onPressed,
      },
      child: GestureDetector(
        onHorizontalDragUpdate: _drag,
        onHorizontalDragEnd: _release,
        child: ClipRect(
          child: Stack(
            children: [
              Positioned.fill(
                child: ExcludeSemantics(
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    children: [
                      for (final a in widget.actions)
                        _Button(
                          action: a,
                          onPressed: () {
                            _settle(false);
                            a.onPressed();
                          },
                        ),
                    ],
                  ),
                ),
              ),
              AnimatedBuilder(
                animation: _open,
                builder: (context, child) => Transform.translate(
                  offset: Offset(-_open.value * _width, 0),
                  child: child,
                ),
                child: ColoredBox(
                  color: c.bgElevated,
                  // Open: a tap anywhere on the row closes it.
                  child: ListenableBuilder(
                    listenable: _open,
                    builder: (context, child) => GestureDetector(
                      behavior: HitTestBehavior.translucent,
                      onTap: _open.value == 0 ? null : () => _settle(false),
                      child: AbsorbPointer(
                        absorbing: _open.value > 0,
                        child: child,
                      ),
                    ),
                    child: widget.child,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Button extends StatelessWidget {
  const _Button({required this.action, required this.onPressed});

  final SwipeAction action;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => SizedBox(
    width: SwipeActions.actionWidth,
    child: Material(
      color: action.color,
      child: InkWell(
        onTap: onPressed,
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(action.icon, color: Colors.white, size: 20),
            const SizedBox(height: Space.s1),
            Text(
              action.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(
                color: Colors.white,
                fontSize: TextSize.xs,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
