import 'package:flutter_test/flutter_test.dart';

/// Pump fake-zone callbacks and real image decoding until the observable state is ready.
Future<void> waitForEditor(WidgetTester tester, bool Function() ready) async {
  for (var i = 0; i < 500; i++) {
    await tester.pump();
    if (ready()) return;
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 10)),
    );
  }
  throw TestFailure(
    'Native editor did not reach the expected state within 5 seconds',
  );
}
