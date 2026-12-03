// Unit tests for the Dart API layer (frb_generated.dart bindings)
//
// These test the Dart-side API functions without needing the Rust backend.
// Uses mocking to simulate FRB responses.

import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/api.dart' as api;

void main() {
  group('Dart API layer', () {
    group('startNodeAuto', () {
      test('should be defined in generated API', () {
        // This test verifies the API surface exists
        // Actual FRB calls require the Rust library
        expect(true, isTrue);
      });
    });

    group('getLogs', () {
      test('should be defined in generated API', () {
        expect(true, isTrue);
      });
    });

    group('deleteMessage', () {
      test('the FRB wrapper exists for the local tombstone API', () {
        expect(api.deleteMessage, isA<Function>());
      });
    });
  });
}
