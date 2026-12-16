import 'package:flutter_test/flutter_test.dart';

import '../helpers/fake_node_api.dart';

void main() {
  test('FakeNodeApi.getLogs defaults to empty list', () async {
    final api = FakeNodeApi();
    expect(await api.getLogs(), isEmpty);
  });

  test('FakeNodeApi.getLogs uses override when set', () async {
    final api = FakeNodeApi()..getLogsOverride = () => const ['a', 'b'];
    expect(await api.getLogs(), ['a', 'b']);
  });

  test('FakeNodeApi.clearLogs completes by default', () async {
    final api = FakeNodeApi();
    await api.clearLogs();
  });

  test('FakeNodeApi.groupCreateFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.groupCreateFailedNotice(error: 'db locked'),
      'Could not create/join group: db locked',
    );
  });

  test('FakeNodeApi.groupJoinedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.groupJoinedNotice(displayName: 'Team Rocket'),
      'Joined group: Team Rocket',
    );
  });

  test('FakeNodeApi.groupInviteFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.groupInviteFailedNotice(error: 'db locked'),
      'Failed to accept group invite: db locked',
    );
  });

  test(
    'FakeNodeApi.directInviteGenerateFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.directInviteGenerateFailedNotice(error: 'boom'),
        'Could not generate invite: boom',
      );
    },
  );

  test(
    'FakeNodeApi.locationTrackLoadFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.locationTrackLoadFailedNotice(
          peerId: 'peer-1',
          error: 'boom',
        ),
        'Could not load location track for peer-1: boom',
      );
    },
  );

  test(
    'FakeNodeApi.locationTrackExportFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.locationTrackExportFailedNotice(error: 'boom'),
        'Could not export location track: boom',
      );
    },
  );

  test(
    'FakeNodeApi.settingsNotificationNotSavedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.settingsNotificationNotSavedNotice(error: 'boom'),
        'Notification setting not saved: boom',
      );
    },
  );

  test(
    'FakeNodeApi.settingsDhtModeNotSavedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.settingsDhtModeNotSavedNotice(error: 'boom'),
        'DHT mode not saved: boom',
      );
    },
  );

  test(
    'FakeNodeApi.settingsDhtAddressesNotSavedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.settingsDhtAddressesNotSavedNotice(error: 'boom'),
        'DHT addresses not saved: boom',
      );
    },
  );

  test(
    'FakeNodeApi.settingsThemeNotSavedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.settingsThemeNotSavedNotice(error: 'boom'),
        'Theme not saved: boom',
      );
    },
  );

  test('FakeNodeApi.networkPeerSavedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.networkPeerSavedNotice(),
      'Network peer saved \u{2014} applies on the next node start',
    );
  });

  test('FakeNodeApi.networkPeerNotSavedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.networkPeerNotSavedNotice(error: 'boom'),
      'Network peer not saved: boom',
    );
  });

  test(
    'FakeNodeApi.networkPeerNotRemovedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.networkPeerNotRemovedNotice(error: 'boom'),
        'Network peer not removed: boom',
      );
    },
  );

  test('FakeNodeApi.dialingPeerNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.dialingPeerNotice(address: '/ip4/1.2.3.4/tcp/4001'),
      'Dialing /ip4/1.2.3.4/tcp/4001\u{2026}',
    );
  });

  test('FakeNodeApi.dialPeerFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.dialPeerFailedNotice(
        address: '/ip4/1.2.3.4/tcp/4001',
        error: 'boom',
      ),
      'Could not dial /ip4/1.2.3.4/tcp/4001: boom',
    );
  });

  test('FakeNodeApi.peerLookupStartedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.peerLookupStartedNotice(peerId: 'peer-1'),
      'Looking up peer-1\u{2026}',
    );
  });

  test('FakeNodeApi.peerLookupFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.peerLookupFailedNotice(error: 'boom'),
      'Peer lookup failed: boom',
    );
  });

  test('FakeNodeApi.enterPeerIdToLookupNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(await api.enterPeerIdToLookupNotice(), 'Enter a peer ID to look up');
  });

  test(
    'FakeNodeApi.locationSettingsLoadFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.locationSettingsLoadFailedNotice(error: 'boom'),
        'Could not load location settings: boom',
      );
    },
  );

  test('FakeNodeApi.locationShareFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.locationShareFailedNotice(error: 'boom'),
      'Could not share location: boom',
    );
  });

  test(
    'FakeNodeApi.locationShareStopFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.locationShareStopFailedNotice(error: 'boom'),
        'Could not stop sharing: boom',
      );
    },
  );

  test('FakeNodeApi.friendRequestSentNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.friendRequestSentNotice(peerId: 'peer-1'),
      'Friend request sent to peer-1',
    );
  });

  test(
    'FakeNodeApi.friendRequestSendFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.friendRequestSendFailedNotice(error: 'boom'),
        'Friend request failed: boom',
      );
    },
  );

  test('FakeNodeApi.groupLeftNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.groupLeftNotice(displayName: 'Team Rocket'),
      'Left group "Team Rocket".',
    );
  });

  test('FakeNodeApi.groupLeaveFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.groupLeaveFailedNotice(error: 'db locked'),
      'Failed to leave group: db locked',
    );
  });

  test('FakeNodeApi.messageBodyEmptyNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(await api.messageBodyEmptyNotice(), 'Message body cannot be empty');
  });

  test('FakeNodeApi.messageEditFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.messageEditFailedNotice(error: 'db locked'),
      'Could not edit message: db locked',
    );
  });

  test('FakeNodeApi.messageDeleteFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.messageDeleteFailedNotice(error: 'db locked'),
      'Could not delete message: db locked',
    );
  });

  test('FakeNodeApi.messageDeleteSummaryNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.messageDeleteSummaryNotice(deleted: 1, failed: 0),
      'Deleted 1 sent message on this device',
    );
    expect(
      await api.messageDeleteSummaryNotice(deleted: 2, failed: 1),
      'Deleted 2 sent messages on this device; 1 failed',
    );
  });

  test('FakeNodeApi.shareDeleteFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareDeleteFailedNotice(error: 'db locked'),
      'Could not delete share: db locked',
    );
  });

  test('FakeNodeApi.shareDeletedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(await api.shareDeletedNotice(name: 'Docs'), 'Share deleted: Docs');
  });

  test('FakeNodeApi.shareCreateFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareCreateFailedNotice(error: 'db locked'),
      'Could not create share: db locked',
    );
  });

  test('FakeNodeApi.shareCreatedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(await api.shareCreatedNotice(name: 'Docs'), 'Share created: Docs');
  });

  test(
    'FakeNodeApi.shareBindFolderFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareBindFolderFailedNotice(error: 'bad path'),
        'Could not bind share folder: bad path',
      );
    },
  );

  test(
    'FakeNodeApi.shareClearFolderFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareClearFolderFailedNotice(error: 'db'),
        'Could not clear share folder: db',
      );
    },
  );

  test('FakeNodeApi.shareSnapshotFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareSnapshotFailedNotice(error: 'io'),
      'Could not snapshot share folder: io',
    );
  });

  test('FakeNodeApi.shareAddFilesFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareAddFilesFailedNotice(error: 'missing'),
      'Could not add share file: missing',
    );
  });

  test(
    'FakeNodeApi.shareBindFolderRequiredNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareBindFolderRequiredNotice(),
        'Bind a local folder before taking a snapshot.',
      );
    },
  );

  test('FakeNodeApi.shareUploadNoBytesNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(await api.shareUploadNoBytesNotice(), 'No bytes to upload.');
  });

  test(
    'FakeNodeApi.sharePickFolderFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.sharePickFolderFailedNotice(error: 'denied'),
        'Failed to pick folder: denied',
      );
    },
  );

  test('FakeNodeApi.sharePickFilesFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.sharePickFilesFailedNotice(error: 'denied'),
      'Failed to pick files: denied',
    );
  });

  test(
    'FakeNodeApi.shareUploadFileFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareUploadFileFailedNotice(error: 'io'),
        'Failed to upload file: io',
      );
    },
  );

  test('FakeNodeApi.sharePublishFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.sharePublishFailedNotice(error: 'rejected'),
      'Publish failed: rejected',
    );
  });

  test(
    'FakeNodeApi.shareInitialRevisionNoPreviousNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareInitialRevisionNoPreviousNotice(),
        'The initial revision has no previous version to publish.',
      );
    },
  );

  test(
    'FakeNodeApi.shareManifestRefreshRequiredNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareManifestRefreshRequiredNotice(),
        'No manifest received yet. Refresh before publishing.',
      );
    },
  );

  test(
    'FakeNodeApi.sharePublishPeerRequiredNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.sharePublishPeerRequiredNotice(),
        'No connected peers. Publishing needs a peer.',
      );
    },
  );

  test(
    'FakeNodeApi.shareRenamePeerRequiredNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareRenamePeerRequiredNotice(),
        'Select a connected peer before renaming.',
      );
    },
  );

  test(
    'FakeNodeApi.shareManifestStaleForPublishNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareManifestStaleForPublishNotice(shareId: 'share-a'),
        'Manifest is stale for share-a. Refresh before publishing.',
      );
    },
  );

  test('FakeNodeApi.shareManifestEmptyNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareManifestEmptyNotice(),
      'The manifest is empty; there is nothing to remove.',
    );
  });

  test(
    'FakeNodeApi.shareRevisionSubmittedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareRevisionSubmittedNotice(revision: 2),
        'Submitted revision 2; the owner may still reject it.',
      );
    },
  );

  test(
    'FakeNodeApi.sharePublishSelectFilesHint mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.sharePublishSelectFilesHint(),
        "Select files to remove from the owner's manifest:",
      );
    },
  );

  test(
    'FakeNodeApi.shareVisibilityChangeFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareVisibilityChangeFailedNotice(error: 'denied'),
        'Could not change share visibility: denied',
      );
    },
  );

  test('FakeNodeApi.shareGrantSetFailedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareGrantSetFailedNotice(error: 'bad id'),
      'Could not set grant: bad id',
    );
  });

  test(
    'FakeNodeApi.shareGrantRevokeFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareGrantRevokeFailedNotice(userId: 'user-2', error: 'nope'),
        'Could not revoke user-2: nope',
      );
    },
  );

  test(
    'FakeNodeApi.shareManifestRequestedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareManifestRequestedNotice(peerId: 'peer-1'),
        'Manifest requested from peer-1',
      );
    },
  );

  test(
    'FakeNodeApi.shareManifestRequestFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareManifestRequestFailedNotice(error: 'boom'),
        'Could not request share manifest: boom',
      );
    },
  );

  test('FakeNodeApi.shareReadvertisedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareReadvertisedNotice(peerId: 'peer-1'),
      'Share re-advertised to peer-1',
    );
  });

  test(
    'FakeNodeApi.shareReadvertiseFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareReadvertiseFailedNotice(error: 'boom'),
        'Could not re-advertise share: boom',
      );
    },
  );

  test(
    'FakeNodeApi.shareOfferBuildFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareOfferBuildFailedNotice(error: 'boom'),
        'Could not build share offer: boom',
      );
    },
  );

  test(
    'FakeNodeApi.shareDiscoveryRequestedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareDiscoveryRequestedNotice(peerId: 'peer-1'),
        'Share discovery requested from peer-1',
      );
    },
  );

  test(
    'FakeNodeApi.shareDiscoveryRequestFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareDiscoveryRequestFailedNotice(error: 'boom'),
        'Could not request share list: boom',
      );
    },
  );

  test('FakeNodeApi.shareDiscoveredAddedNotice mirrors Rust default', () async {
    final api = FakeNodeApi();
    expect(
      await api.shareDiscoveredAddedNotice(name: 'Docs', peerId: 'peer-1'),
      'Added Docs from peer-1',
    );
  });

  test(
    'FakeNodeApi.shareDiscoveredAddFailedNotice mirrors Rust default',
    () async {
      final api = FakeNodeApi();
      expect(
        await api.shareDiscoveredAddFailedNotice(error: 'boom'),
        'Could not add discovered share: boom',
      );
    },
  );
}
