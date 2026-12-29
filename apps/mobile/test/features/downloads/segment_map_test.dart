import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/features/downloads/presentation/download_details_page.dart';

void main() {
  testWidgets('one bar per connection, filled to its progress', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SegmentMap(fills: [1, 0.5, 0, 0.25], color: Colors.blue),
        ),
      ),
    );
    final fills = tester
        .widgetList<FractionallySizedBox>(find.byType(FractionallySizedBox))
        .map((b) => b.heightFactor)
        .toList();
    expect(fills, [1, 0.5, 0, 0.25]);
  });
}
