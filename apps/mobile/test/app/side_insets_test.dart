import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/widgets/side_insets.dart';

void main() {
  testWidgets('screens stay clear of a side inset (iPhone Duo closed)', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(466, 678);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    late EdgeInsets inner;
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(
          size: Size(466, 678),
          padding: EdgeInsets.only(right: 84, bottom: 34),
        ),
        child: MaterialApp(
          home: SideInsets(
            child: Builder(
              builder: (context) {
                inner = MediaQuery.paddingOf(context);
                return const SizedBox.expand(key: Key('screen'));
              },
            ),
          ),
        ),
      ),
    );
    final box = tester.getRect(find.byKey(const Key('screen')));
    expect(box.right, 466 - 84);
    expect(box.left, 0);
    // The sides are taken; the bottom is still for the Scaffold to handle.
    expect(inner.right, 0);
    expect(inner.bottom, 34);
  });
}
