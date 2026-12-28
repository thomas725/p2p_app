import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/location.dart';

void main() {
  group('webAccelerationIndicatesMotion', () {
    test('rest is not motion', () {
      expect(webAccelerationIndicatesMotion(x: 0, y: 0, z: 0), isFalse);
    });

    test('small noise below threshold is not motion', () {
      expect(webAccelerationIndicatesMotion(x: 0.1, y: 0.1, z: 0.1), isFalse);
    });

    test('clear movement above threshold is motion', () {
      expect(webAccelerationIndicatesMotion(x: 1.0, y: 0.0, z: 0.0), isTrue);
    });
  });

  group('webLocationUnavailableReason', () {
    test('insecure context is reported', () {
      expect(
        webLocationUnavailableReason(
          secureContext: false,
          permissionGranted: true,
        ),
        'Location sharing needs a secure context (HTTPS or localhost).',
      );
    });

    test('denied permission is reported', () {
      expect(
        webLocationUnavailableReason(
          secureContext: true,
          permissionGranted: false,
        ),
        'Location permission was denied in the browser.',
      );
    });

    test('available when secure and permitted', () {
      expect(
        webLocationUnavailableReason(
          secureContext: true,
          permissionGranted: true,
        ),
        isNull,
      );
    });
  });

  group('device location reason helpers', () {
    test('permission denied reason is canonical', () {
      expect(
        deviceLocationPermissionDeniedReason(),
        'Location permission was denied on this device.',
      );
    });

    test('unavailable reason is canonical', () {
      expect(
        deviceLocationUnavailableReason(),
        'Location is unavailable on this device.',
      );
    });

    test('Noop adapter uses canonical unavailable reason', () {
      expect(
        locationDeviceUnavailableReason(const NoopLocationAdapter()),
        deviceLocationUnavailableReason(),
      );
    });
  });
}
