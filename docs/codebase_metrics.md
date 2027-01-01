# Codebase Metrics

## Summary

| Metric                |     Value |
|:----------------------|:----------|
| Total Rust Files      |       216 |
| Total Rust Lines      |    68,673 |
| Total Rust Chars      | 2,600,663 |
| Avg Lines/Rust File   |       317 |
| Avg Chars/Rust File   |    12,040 |
| Total Dart Files      |       104 |
| Total Dart Lines      |    45,760 |
| Total Dart Chars      | 1,461,979 |
| Avg Lines/Dart File   |       440 |
| Avg Chars/Dart File   |    14,057 |
| Covered Dart Lines    | 6,373 / 14,918 (43%) |
| Total Kotlin Files    |         5 |
| Total Kotlin Lines    |     1,066 |
| Total Kotlin Chars    |    39,756 |
| Avg Lines/Kotlin File |       213 |
| Avg Chars/Kotlin File |     7,951 |

**Grand Total:** 325 files, 115,499 lines, 4,102,398 characters

## Rust Source Files

| Folder                    | File                     | Depth | Chars | Lines | Testable | Covered | Purpose                                            |
|:--------------------------|:-------------------------|------:|------:|------:|---------:|--------:|---------------------------------------------------:|
| /                         | build.rs                 |     5 |  5412 |   157 |        - |       - | Build script                                       |
| src                       | behavior.rs              |     6 | 18756 |   455 |        - |       - | Network behavior definitions                       |
| src                       | blocklist.rs             |     2 |  4185 |   110 |        - |       - | Source file                                        |
| src                       | call_media.rs            |     3 |  8134 |   227 |        - |       - | Source file                                        |
| src                       | calls.rs                 |     3 |  3262 |    90 |        - |       - | Call session state machine (signaling)             |
| src                       | clipboard.rs             |     3 |  3617 |    98 |        - |       - | Source file                                        |
| src                       | connected.rs             |     3 |  5235 |   153 |        - |       - | Connected peers tracking & monitoring              |
| src                       | contacts.rs              |     4 | 16007 |   448 |        - |       - | Canonical contacts-roster model                    |
| src                       | db_encryption.rs         |     4 | 23004 |   679 |        - |       - | Source file                                        |
| src                       | dht_routing_cache.rs     |     4 |  8228 |   276 |        - |       - | Source file                                        |
| src                       | direct_invite.rs         |     4 | 15752 |   419 |        - |       - | Source file                                        |
| src                       | dm_outbox.rs             |     3 |  5265 |   142 |        - |       - | Source file                                        |
| src                       | e2e.rs                   |     4 | 16740 |   410 |        - |       - | Source file                                        |
| src                       | export.rs                |     4 |  4780 |   137 |        - |       - | Source file                                        |
| src                       | file_transfer.rs         |     6 | 18666 |   467 |        - |       - | Source file                                        |
| src                       | files.rs                 |     4 | 17911 |   478 |        - |       - | Content-addressed attachment store                 |
| src                       | fmt.rs                   |     4 | 10202 |   301 |        - |       - | Formatting & display utilities                     |
| src                       | frb_generated.rs         |     7 | 601799 | 14715 |        - |       - | flutter_rust_bridge codegen                        |
| src                       | friend_request.rs        |     6 | 23104 |   631 |        - |       - | Source file                                        |
| src                       | groups.rs                |     3 | 19013 |   494 |        - |       - | Group management & persistence                     |
| src                       | identity.rs              |     4 | 18540 |   477 |        - |       - | Users, account keys & device bindings              |
| src                       | lib.rs                   |     1 |  7798 |   211 |        - |       - | Module declarations & re-exports                   |
| src                       | location.rs              |     5 | 22362 |   619 |        - |       - | Source file                                        |
| src                       | logging.rs               |     5 | 15098 |   450 |        - |       - | Logging utilities & setup                          |
| src                       | messages.rs              |     4 | 12983 |   336 |        - |       - | Message persistence & retrieval                    |
| src                       | mobile_api.rs            |     4 | 26018 |   710 |        - |       - | Mobile FRB API surface                             |
| src                       | mobile_node.rs           |     6 | 30046 |   741 |        - |       - | Mobile node lifecycle & swarm                      |
| src                       | network.rs               |     3 |  2655 |    84 |        - |       - | Network size classification                        |
| src                       | network_config.rs        |     3 |  7751 |   216 |        - |       - | Source file                                        |
| src                       | nickname.rs              |     5 | 15835 |   422 |        - |       - | Nickname management                                |
| src                       | notifications.rs         |     3 | 10739 |   300 |        - |       - | Source file                                        |
| src                       | peer_lookup.rs           |     5 |  3246 |    88 |        - |       - | Source file                                        |
| src                       | peers.rs                 |     4 | 11161 |   313 |        - |       - | Peer management & tracking                         |
| src                       | port_mapping_fallback.rs |     5 | 11793 |   330 |        - |       - | Source file                                        |
| src                       | reactions.rs             |     5 | 17802 |   474 |        - |       - | Source file                                        |
| src                       | relay.rs                 |     5 |  3764 |    95 |        - |       - | Source file                                        |
| src                       | reply.rs                 |     4 |  7747 |   206 |        - |       - | Source file                                        |
| src                       | settings.rs              |     4 | 18372 |   496 |        - |       - | Source file                                        |
| src                       | shares.rs                |     3 | 15120 |   452 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src                       | shares_json.rs           |     4 |  8316 |   248 |        - |       - | Source file                                        |
| src                       | sort.rs                  |     3 |  3772 |   110 |        - |       - | Source file                                        |
| src                       | swarm_handler.rs         |     6 |  9686 |   243 |        - |       - | Network event translation                          |
| src                       | theme.rs                 |     4 |  7021 |   231 |        - |       - | Source file                                        |
| src                       | transcript.rs            |     3 |  2589 |    71 |        - |       - | Source file                                        |
| src                       | tui_helpers.rs           |     4 |  5198 |   175 |        - |       - | TUI helper functions & utilities                   |
| src                       | tui_tabs.rs              |     6 | 12036 |   346 |        - |       - | Tab management & navigation                        |
| src/api                   | identity.rs              |     2 |  9553 |   250 |        - |       - | Users, account keys & device bindings              |
| src/api                   | interop.rs               |     3 |  6799 |   215 |        - |       - | Source file                                        |
| src/api                   | location.rs              |     2 |  6697 |   183 |        - |       - | Source file                                        |
| src/api                   | messaging.rs             |     2 | 15633 |   429 |        - |       - | Source file                                        |
| src/api                   | mod.rs                   |     3 |  2582 |    75 |        - |       - | FRB API surface                                    |
| src/api                   | node.rs                  |     2 | 10784 |   311 |        - |       - | Source file                                        |
| src/api                   | shares.rs                |     3 | 18146 |   509 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/api/notices           | friend.rs                |     1 |  3617 |   108 |        - |       - | Source file                                        |
| src/api/notices           | message.rs               |     1 |  2626 |    81 |        - |       - | Source file                                        |
| src/api/notices           | mod.rs                   |     1 |  9500 |   304 |        - |       - | Module declarations                                |
| src/api/notices           | share.rs                 |     2 |  9520 |   281 |        - |       - | Source file                                        |
| src/behavior              | wire.rs                  |     3 | 21054 |   518 |        - |       - | Source file                                        |
| src/bin                   | p2p_chat.rs              |     7 |  8639 |   243 |        - |       - | CLI chat application                               |
| src/bin                   | p2p_chat_server.rs       |     4 |  5335 |   150 |        - |       - | Headless node + web server entry point             |
| src/bin                   | p2p_chat_tui.rs          |     6 | 14699 |   411 |        - |       - | Main TUI application entry point                   |
| src/bin                   | tox_trifa_smoke.rs       |     5 |  4722 |   124 |        - |       - | Source file                                        |
| src/bin/tui               | call_actions.rs          |     4 |  8227 |   233 |        - |       - | Source file                                        |
| src/bin/tui               | call_audio.rs            |     6 | 19279 |   540 |        - |       - | Source file                                        |
| src/bin/tui               | click_handlers.rs        |     4 |  9268 |   228 |        - |       - | Click handlers & index mapping                     |
| src/bin/tui               | command_events.rs        |     5 | 24263 |   626 |        - |       - | Source file                                        |
| src/bin/tui               | command_processor.rs     |     6 |  2954 |    82 |        - |       - | Event routing & state updates                      |
| src/bin/tui               | contact_actions.rs       |     7 |  8567 |   230 |        - |       - | Source file                                        |
| src/bin/tui               | dm_message_load.rs       |     4 |  6366 |   159 |        - |       - | Source file                                        |
| src/bin/tui               | early_out.rs             |     3 |  6591 |   162 |        - |       - | Source file                                        |
| src/bin/tui               | event_appliers.rs        |     4 | 14826 |   434 |        - |       - | Source file                                        |
| src/bin/tui               | group_actions.rs         |     5 |  3206 |    78 |        - |       - | Source file                                        |
| src/bin/tui               | group_message_load.rs    |     3 |  3695 |    94 |        - |       - | Source file                                        |
| src/bin/tui               | input_processor.rs       |     7 | 21659 |   545 |        - |       - | Input event routing & processing                   |
| src/bin/tui               | key_probe.rs             |     5 |  6907 |   197 |        - |       - | Keyboard enhancement probe                         |
| src/bin/tui               | location_export.rs       |     5 | 20929 |   557 |        - |       - | Source file                                        |
| src/bin/tui               | main_loop.rs             |     6 | 17940 |   462 |        - |       - | Task orchestration & async                         |
| src/bin/tui               | message_actions.rs       |     5 | 11516 |   286 |        - |       - | Source file                                        |
| src/bin/tui               | message_click.rs         |     5 |  4055 |    96 |        - |       - | Source file                                        |
| src/bin/tui               | message_handlers.rs      |     5 | 21423 |   651 |        - |       - | Message sending logic                              |
| src/bin/tui               | message_restore.rs       |     2 |  1834 |    50 |        - |       - | Source file                                        |
| src/bin/tui               | navigation_actions.rs    |     5 | 13373 |   320 |        - |       - | Source file                                        |
| src/bin/tui               | nickname_actions.rs      |     5 |  9210 |   240 |        - |       - | Source file                                        |
| src/bin/tui               | peer_lookup_actions.rs   |     3 |  5092 |   136 |        - |       - | Source file                                        |
| src/bin/tui               | peer_row_click.rs        |     2 |  2180 |    55 |        - |       - | Source file                                        |
| src/bin/tui               | peer_trust_actions.rs    |     5 |  6806 |   173 |        - |       - | Source file                                        |
| src/bin/tui               | prompt_actions.rs        |     5 |  7813 |   220 |        - |       - | Source file                                        |
| src/bin/tui               | scroll_handlers.rs       |     4 | 20420 |   540 |        - |       - | Scroll & hover-aware navigation                    |
| src/bin/tui               | scroll_selection.rs      |     3 |  2616 |    84 |        - |       - | Source file                                        |
| src/bin/tui               | search_actions.rs        |     4 |  3741 |   106 |        - |       - | Source file                                        |
| src/bin/tui               | settings_actions.rs      |     4 |  9435 |   238 |        - |       - | Source file                                        |
| src/bin/tui               | state.rs                 |     4 | 32012 |   683 |        - |       - | Shared application state                           |
| src/bin/tui               | state_prompts.rs         |     1 |  3864 |   108 |        - |       - | Source file                                        |
| src/bin/tui               | tab_click.rs             |     5 |  1828 |    47 |        - |       - | Source file                                        |
| src/bin/tui               | transcript_export.rs     |     3 |  2925 |    73 |        - |       - | Source file                                        |
| src/bin/tui/render_loop   | layout.rs                |     5 |  5267 |   131 |        - |       - | UI layout component rendering                      |
| src/bin/tui/render_loop   | mod.rs                   |     6 | 15173 |   370 |        - |       - | Render loop orchestration (60 FPS)                 |
| src/bin/tui/render_loop   | popup.rs                 |     6 |  4185 |   120 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | click.rs                 |     3 |  1877 |    42 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | creation.rs              |     4 |  8297 |   213 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | discovery.rs             |     4 |  3980 |   112 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | grants.rs                |     4 |  7357 |   200 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | keys.rs                  |     5 |  5657 |   166 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | manifest.rs              |     4 | 10562 |   290 |        - |       - | Source file                                        |
| src/bin/tui/share_actions | mod.rs                   |     0 |   245 |    14 |        - |       - | Module declarations                                |
| src/bin/tui/share_actions | peers.rs                 |     6 |  3313 |    96 |        - |       - | Peer management & tracking                         |
| src/bin/tui/state         | contacts.rs              |     8 | 12521 |   298 |        - |       - | Canonical contacts-roster model                    |
| src/bin/tui/state         | editing.rs               |     6 |  6325 |   149 |        - |       - | Source file                                        |
| src/bin/tui/state         | init.rs                  |     4 |  4309 |   125 |        - |       - | Source file                                        |
| src/bin/tui/state         | message_search.rs        |     5 | 10623 |   282 |        - |       - | Source file                                        |
| src/bin/tui/state         | prompts.rs               |     4 | 18713 |   487 |        - |       - | Source file                                        |
| src/bin/tui/state         | shares.rs                |     4 | 19976 |   482 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/bin/tui/state         | transcript.rs            |     7 | 23076 |   574 |        - |       - | Source file                                        |
| src/db                    | lock.rs                  |     5 |  8829 |   246 |        - |       - | Source file                                        |
| src/db                    | mod.rs                   |     5 | 21306 |   521 |        - |       - | Module declarations                                |
| src/file_transfer         | serve.rs                 |     5 |  2431 |    63 |        - |       - | Source file                                        |
| src/files                 | gc.rs                    |     3 |  8513 |   206 |        - |       - | Source file                                        |
| src/files                 | receive.rs               |     8 |  7116 |   187 |        - |       - | Source file                                        |
| src/fmt/notices           | group.rs                 |     1 |  2074 |    71 |        - |       - | Source file                                        |
| src/fmt/notices           | message.rs               |     2 |  4138 |   143 |        - |       - | Source file                                        |
| src/fmt/notices           | mod.rs                   |     1 |  3017 |   101 |        - |       - | Module declarations                                |
| src/fmt/notices           | peer.rs                  |     2 |  3736 |   128 |        - |       - | Source file                                        |
| src/fmt/notices           | share.rs                 |     2 | 16430 |   525 |        - |       - | Source file                                        |
| src/friend_request        | queue.rs                 |     2 |  2803 |    84 |        - |       - | Source file                                        |
| src/generated             | columns.rs               |     1 |  5251 |   123 |        - |       - | Auto-generated column definitions                  |
| src/generated             | mod.rs                   |     0 |   488 |    11 |        - |       - | Module declarations                                |
| src/generated             | models_insertable.rs     |     1 | 13543 |   391 |        - |       - | Insertable data models                             |
| src/generated             | models_queryable.rs      |     1 | 17333 |   480 |        - |       - | Queryable data models                              |
| src/generated             | schema.rs                |     2 | 10920 |   386 |        - |       - | Database schema (Diesel)                           |
| src/groups                | members.rs               |     3 |  2449 |    72 |        - |       - | Source file                                        |
| src/groups                | topic.rs                 |     3 |  4823 |   138 |        - |       - | Source file                                        |
| src/identity              | binding.rs               |     4 | 15377 |   411 |        - |       - | Source file                                        |
| src/interop               | mod.rs                   |     3 |  3613 |   122 |        - |       - | Module declarations                                |
| src/interop               | service.rs               |     6 | 13643 |   427 |        - |       - | Source file                                        |
| src/interop               | store.rs                 |     4 |  8669 |   240 |        - |       - | Source file                                        |
| src/interop               | tox.rs                   |     4 | 21649 |   672 |        - |       - | Source file                                        |
| src/interop               | tox_sys.rs               |     2 |  5950 |   181 |        - |       - | Source file                                        |
| src/location              | track.rs                 |     5 | 10953 |   284 |        - |       - | Source file                                        |
| src/messages              | edit.rs                  |     3 |  4660 |   109 |        - |       - | Source file                                        |
| src/messages              | receipts.rs              |     5 |  6023 |   163 |        - |       - | Source file                                        |
| src/messages              | stats.rs                 |     4 |  4262 |   114 |        - |       - | Source file                                        |
| src/mobile_node           | chat.rs                  |     5 |  5363 |   160 |        - |       - | Source file                                        |
| src/mobile_node           | control.rs               |     4 |  3067 |    80 |        - |       - | Source file                                        |
| src/mobile_node           | event_json.rs            |     4 | 13485 |   370 |        - |       - | Source file                                        |
| src/mobile_node           | event_loop.rs            |     5 |  5309 |   121 |        - |       - | Source file                                        |
| src/mobile_node           | groups.rs                |     4 |  8511 |   216 |        - |       - | Group management & persistence                     |
| src/mobile_node           | incoming.rs              |     2 |  2280 |    65 |        - |       - | Source file                                        |
| src/mobile_node           | interactions.rs          |     3 |  9882 |   250 |        - |       - | Source file                                        |
| src/mobile_node           | messages_io.rs           |     4 |  5892 |   162 |        - |       - | Source file                                        |
| src/mobile_node           | peers.rs                 |     5 |  2944 |    81 |        - |       - | Peer management & tracking                         |
| src/mobile_node           | search.rs                |     3 |  3667 |    95 |        - |       - | Source file                                        |
| src/net_diag              | details.rs               |     5 |  8342 |   233 |        - |       - | Source file                                        |
| src/net_diag              | dht.rs                   |     3 |  2392 |    75 |        - |       - | Source file                                        |
| src/net_diag              | interfaces.rs            |     4 |  2720 |    76 |        - |       - | Source file                                        |
| src/net_diag              | mod.rs                   |     3 | 10052 |   264 |        - |       - | Module declarations                                |
| src/net_diag              | quality.rs               |     3 |  3419 |    93 |        - |       - | Source file                                        |
| src/net_diag              | reachability.rs          |     3 |  3920 |   111 |        - |       - | Source file                                        |
| src/net_diag              | relay.rs                 |     3 |  2254 |    68 |        - |       - | Source file                                        |
| src/net_diag              | snapshot.rs              |     3 |  3322 |    74 |        - |       - | Source file                                        |
| src/shares                | add_files.rs             |     4 |  8030 |   198 |        - |       - | Source file                                        |
| src/shares                | apply.rs                 |     4 |  7183 |   201 |        - |       - | Source file                                        |
| src/shares                | grants.rs                |     3 |  3019 |    85 |        - |       - | Source file                                        |
| src/shares                | local_files.rs           |     7 | 15743 |   376 |        - |       - | Source file                                        |
| src/shares                | manifest_store.rs        |     6 |  8290 |   192 |        - |       - | Source file                                        |
| src/shares                | offer.rs                 |     4 |  3475 |    89 |        - |       - | Source file                                        |
| src/shares                | owners.rs                |     3 |  5695 |   144 |        - |       - | Source file                                        |
| src/shares                | revise.rs                |     3 |  4336 |   105 |        - |       - | Source file                                        |
| src/shares                | snapshot.rs              |     6 |  4523 |   111 |        - |       - | Source file                                        |
| src/shares                | store.rs                 |     3 |  6416 |   179 |        - |       - | Source file                                        |
| src/swarm_handler         | connection.rs            |     5 |  9219 |   234 |        - |       - | Source file                                        |
| src/swarm_handler         | discovery.rs             |     6 | 14341 |   393 |        - |       - | Source file                                        |
| src/swarm_handler         | dispatch.rs              |     5 |  8476 |   233 |        - |       - | Source file                                        |
| src/swarm_handler         | dm.rs                    |     5 | 19781 |   468 |        - |       - | Source file                                        |
| src/swarm_handler         | events.rs                |     5 | 18948 |   478 |        - |       - | Source file                                        |
| src/swarm_handler         | groups.rs                |     6 | 18124 |   443 |        - |       - | Group management & persistence                     |
| src/swarm_handler         | ingress.rs               |     4 |  6072 |   171 |        - |       - | Source file                                        |
| src/swarm_handler         | relay_state.rs           |     5 |  4640 |   128 |        - |       - | Source file                                        |
| src/swarm_handler         | shares.rs                |     7 | 13241 |   371 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/swarm_handler         | signaling.rs             |     6 | 13421 |   354 |        - |       - | Source file                                        |
| src/swarm_handler         | trust.rs                 |     5 | 11316 |   315 |        - |       - | Source file                                        |
| src/tui_helpers           | contacts_table.rs        |     5 | 15293 |   457 |        - |       - | Source file                                        |
| src/tui_render            | chat.rs                  |     4 |  7945 |   218 |        - |       - | TUI chat & DM pane renderer                        |
| src/tui_render            | groups.rs                |     5 |  5502 |   147 |        - |       - | TUI groups renderer                                |
| src/tui_render            | log.rs                   |     3 |  1171 |    36 |        - |       - | TUI log renderer                                   |
| src/tui_render            | mod.rs                   |     4 | 11846 |   325 |        - |       - | TUI render chrome & dispatch                       |
| src/tui_render            | peer_info.rs             |     3 |  2794 |    76 |        - |       - | TUI peer-info renderer                             |
| src/tui_render            | peers.rs                 |     5 | 14125 |   384 |        - |       - | TUI peers-table renderer                           |
| src/tui_render            | settings.rs              |     5 | 20741 |   598 |        - |       - | TUI settings renderer                              |
| src/tui_render            | shares.rs                |     4 |  9151 |   243 |        - |       - | TUI shares renderer                                |
| src/tui_render            | shortcuts.rs             |     3 |  7179 |   106 |        - |       - | TUI shortcuts/help renderer                        |
| src/tui_render_state      | helpers.rs               |     4 | 13741 |   405 |        - |       - | Source file                                        |
| src/tui_render_state      | mod.rs                   |     4 | 21077 |   484 |        - |       - | Module declarations                                |
| src/types                 | mod.rs                   |     4 | 10703 |   274 |        - |       - | Module declarations                                |
| src/types                 | swarm_command.rs         |     2 |  8855 |   214 |        - |       - | Source file                                        |
| src/types                 | swarm_event.rs           |     3 |  9306 |   240 |        - |       - | Source file                                        |
| src/web                   | methods.rs               |     5 | 23932 |   693 |        - |       - | Web JSON method dispatch                           |
| src/web                   | mod.rs                   |     7 | 20638 |   521 |        - |       - | Web server (axum HTTP+WS)                          |
| src/web/methods           | blocklist.rs             |     3 |   807 |    26 |        - |       - | Source file                                        |
| src/web/methods           | calls.rs                 |     3 |  1242 |    36 |        - |       - | Call session state machine (signaling)             |
| src/web/methods           | contacts.rs              |     4 |  1779 |    49 |        - |       - | Canonical contacts-roster model                    |
| src/web/methods           | groups.rs                |     4 |  1474 |    45 |        - |       - | Group management & persistence                     |
| src/web/methods           | identity.rs              |     4 |  2202 |    61 |        - |       - | Users, account keys & device bindings              |
| src/web/methods           | interop.rs               |     4 |  2260 |    75 |        - |       - | Source file                                        |
| src/web/methods           | location.rs              |     4 |  4367 |   111 |        - |       - | Source file                                        |
| src/web/methods           | messages.rs              |     4 |  4129 |   111 |        - |       - | Message persistence & retrieval                    |
| src/web/methods           | network_config.rs        |     4 |  2107 |    60 |        - |       - | Source file                                        |
| src/web/methods           | node_state.rs            |     3 |  2388 |    60 |        - |       - | Source file                                        |
| src/web/methods           | shares.rs                |     4 |  9418 |   236 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/web/methods           | ui_helpers.rs            |     5 |  3077 |    87 |        - |       - | Source file                                        |
| src/web/methods/notices   | actions.rs               |     4 |  4139 |   100 |        - |       - | Source file                                        |
| src/web/methods/notices   | mod.rs                   |     4 | 11061 |   266 |        - |       - | Module declarations                                |
| src/web/methods/notices   | placeholders.rs          |     3 |  4026 |    79 |        - |       - | Source file                                        |
| src/web/methods/notices   | shares.rs                |     4 |  7789 |   186 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/web/params            | location.rs              |     3 |  7431 |   284 |        - |       - | Source file                                        |
| src/web/params            | mod.rs                   |     1 |  9580 |   361 |        - |       - | Module declarations                                |
| src/web/params            | shares.rs                |     1 |  3577 |   151 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |

**Total:** 216 files, 68,673 lines, 2,600,663 characters

## Rust Test Files

| Folder | File                               | Lines | Chars | Depth | Description                           |
|:-------|:-----------------------------------|------:|------:|------:|--------------------------------------:|
| shared | logging_test_utils.rs              |    18 |   877 |     2 | Logging test helpers                  |
| shared | tui_test_state.rs                  |   251 |  7341 |     6 | TUI test state builders               |
| tests  | additional_coverage.rs             |   151 |  4641 |     2 | Additional coverage tests             |
| tests  | attachment_resume.rs               |   148 |  5528 |     4 | Test file                             |
| tests  | behavior.rs                        |   323 |  9936 |     5 | behavior module tests                 |
| tests  | contacts_placeholder_api.rs        |    10 |   266 |     2 | Test file                             |
| tests  | contacts_search.rs                 |   169 |  6070 |     3 | Test file                             |
| tests  | db.rs                              |   245 |  7356 |     3 | database module tests                 |
| tests  | db_selection.rs                    |    73 |  2253 |     3 | Database selection tests              |
| tests  | dht_routing_cache.rs               |   503 | 17904 |     5 | Test file                             |
| tests  | direct_invite_roundtrip.rs         |    55 |  1805 |     4 | Test file                             |
| tests  | export_transcript.rs               |   209 |  6782 |     4 | Test file                             |
| tests  | fmt.rs                             |   507 | 14015 |     2 | fmt module tests                      |
| tests  | fmt_helpers.rs                     |   124 |  3804 |     2 | Test file                             |
| tests  | groups.rs                          |    68 |  2062 |     2 | Test file                             |
| tests  | interop_store.rs                   |   158 |  5495 |     4 | Test file                             |
| tests  | location_integration.rs            |   379 | 13062 |     4 | Test file                             |
| tests  | location_reasons.rs                |    26 |   836 |     2 | Test file                             |
| tests  | logging.rs                         |   335 |  9679 |     3 | logging module tests                  |
| tests  | messages.rs                        |   623 | 20198 |     5 | messages module tests                 |
| tests  | mobile_api_contacts.rs             |    97 |  3382 |     2 | Test file                             |
| tests  | mobile_api_sorting.rs              |    49 |  1385 |     3 | Test file                             |
| tests  | net_diag_quality.rs                |   228 |  7627 |     3 | Test file                             |
| tests  | network.rs                         |    58 |  1926 |     1 | network module tests                  |
| tests  | nickname.rs                        |   449 | 14756 |     5 | nickname module tests                 |
| tests  | nickname_display_fallback.rs       |   175 |  7446 |     4 | Test file                             |
| tests  | notice_fmt.rs                      |   167 |  5437 |     2 | Test file                             |
| tests  | notice_placeholders.rs             |   261 |  7297 |     2 | Test file                             |
| tests  | p2p_integration.rs                 |  1102 | 39748 |    10 | P2P integration tests                 |
| tests  | peers.rs                           |   317 |  9264 |     4 | peers module tests                    |
| tests  | port_mapping_fallback.rs           |   141 |  4961 |     2 | Test file                             |
| tests  | read_receipts.rs                   |   108 |  4192 |     4 | Test file                             |
| tests  | settings_first_run.rs              |    21 |   666 |     2 | Test file                             |
| tests  | shared_api_contracts.rs            |   156 |  5258 |     3 | Test file                             |
| tests  | shares_ops.rs                      |   184 |  6959 |     4 | Test file                             |
| tests  | sort.rs                            |   159 |  4647 |     3 | Test file                             |
| tests  | swarm_handler.rs                   |  1490 | 51606 |     8 | swarm_handler module tests            |
| tests  | tox_interop.rs                     |   450 | 15008 |     4 | Test file                             |
| tests  | tox_interop_store.rs               |    29 |  1042 |     3 | Test file                             |
| tests  | tox_lifecycle_api.rs               |    53 |  2283 |     4 | Test file                             |
| tests  | tox_msgv3_service.rs               |   186 |  7995 |     6 | Test file                             |
| tests  | tox_service_e2e.rs                 |    51 |  2248 |     4 | Test file                             |
| tests  | tui_binary_integration.rs          |   317 | 10001 |     3 | TUI binary integration tests          |
| tests  | tui_chat.rs                        |   745 | 24245 |     4 | TUI chat functionality tests          |
| tests  | tui_helpers.rs                     |   437 | 13396 |     3 | TUI helpers tests                     |
| tests  | tui_integration.rs                 |   771 | 26882 |     4 | TUI integration tests                 |
| tests  | tui_render_integration.rs          |  3905 | 139015 |     6 | TUI render integration tests          |
| tests  | tui_tabs.rs                        |    54 |  1888 |     2 | Test file                             |
| tests  | tui_tasks.rs                       |   245 |  7811 |     7 | TUI task tests                        |
| tests  | types.rs                           |   338 | 10031 |     2 | types module tests                    |
| tests  | web_methods_dispatch.rs            |  1404 | 46498 |     5 | Test file                             |
| unit   | unit_api.rs                        |   269 |  8566 |     4 | Test file                             |
| unit   | unit_behavior.rs                   |   163 |  5540 |     3 | Unit tests for behavior module        |
| unit   | unit_bin_p2p_chat_server.rs        |   129 |  3843 |     2 | Test file                             |
| unit   | unit_bin_tui_click_handlers.rs     |  1183 | 43777 |     4 | Unit tests for TUI click handlers     |
| unit   | unit_bin_tui_command_processor.rs  |  3011 | 101760 |     5 | Unit tests for TUI command processor  |
| unit   | unit_bin_tui_input_processor.rs    | 11803 | 418153 |     6 | Unit tests for TUI input processor    |
| unit   | unit_bin_tui_key_probe.rs          |   138 |  4886 |     3 | Test file                             |
| unit   | unit_bin_tui_main_loop.rs          |   312 |  9505 |     3 | Unit tests for TUI main loop          |
| unit   | unit_bin_tui_message_handlers.rs   |   908 | 30041 |     5 | Unit tests for TUI message handlers   |
| unit   | unit_bin_tui_message_search.rs     |   194 |  6846 |     4 | Test file                             |
| unit   | unit_bin_tui_render_loop_layout.rs |   179 |  6343 |     2 | Test file                             |
| unit   | unit_bin_tui_render_loop_mod.rs    |   692 | 25146 |     4 | Unit tests for TUI render loop        |
| unit   | unit_bin_tui_scroll_handlers.rs    |  1008 | 33132 |     4 | Unit tests for TUI scroll handlers    |
| unit   | unit_bin_tui_search_actions.rs     |   137 |  3961 |     4 | Test file                             |
| unit   | unit_bin_tui_state.rs              |  2142 | 72559 |     3 | Unit tests for TUI state              |
| unit   | unit_bin_tui_test_helpers.rs       |   240 |  8612 |     5 | Unit tests for TUI test helpers       |
| unit   | unit_blocklist.rs                  |   112 |  3932 |     3 | Test file                             |
| unit   | unit_call_media.rs                 |   147 |  4701 |     3 | Test file                             |
| unit   | unit_calls.rs                      |    90 |  2955 |     1 | calls module tests                    |
| unit   | unit_connected.rs                  |   184 |  6013 |     3 | Unit tests for connected module       |
| unit   | unit_contacts.rs                   |   580 | 19035 |     4 | contacts module tests                 |
| unit   | unit_db.rs                         |   326 | 10405 |     3 | Unit tests for database module        |
| unit   | unit_direct_invite.rs              |   238 |  7917 |     3 | Test file                             |
| unit   | unit_dm_outbox.rs                  |   171 |  5813 |     4 | Test file                             |
| unit   | unit_e2e.rs                        |   353 | 13250 |     3 | Test file                             |
| unit   | unit_file_transfer.rs              |   276 |  9628 |     4 | Test file                             |
| unit   | unit_files.rs                      |   620 | 23461 |     4 | files module tests                    |
| unit   | unit_friend_request.rs             |   571 | 20477 |     4 | Test file                             |
| unit   | unit_groups.rs                     |   695 | 25162 |     5 | Unit tests for groups module          |
| unit   | unit_identity.rs                   |   747 | 29217 |     4 | identity module tests                 |
| unit   | unit_lib.rs                        |   297 |  8667 |     3 | Unit tests for library re-exports/api |
| unit   | unit_location.rs                   |   552 | 18973 |     3 | Test file                             |
| unit   | unit_logging.rs                    |   224 |  5685 |     4 | Unit tests for logging module         |
| unit   | unit_messages.rs                   |   757 | 29034 |     4 | Unit tests for messages module        |
| unit   | unit_mobile_api.rs                 |   726 | 23026 |     3 | Test file                             |
| unit   | unit_mobile_node.rs                |  1390 | 44767 |     4 | Test file                             |
| unit   | unit_net_diag.rs                   |   604 | 20146 |     4 | Test file                             |
| unit   | unit_network.rs                    |    71 |  2411 |     2 | Unit tests for network module         |
| unit   | unit_network_config.rs             |   167 |  5564 |     4 | Test file                             |
| unit   | unit_nickname.rs                   |   293 | 10647 |     4 | Unit tests for nickname module        |
| unit   | unit_peer_lookup.rs                |    85 |  2710 |     5 | Test file                             |
| unit   | unit_peers.rs                      |   113 |  3428 |     3 | Unit tests for peers module           |
| unit   | unit_relay.rs                      |    51 |  1450 |     2 | Test file                             |
| unit   | unit_reply.rs                      |   230 |  8222 |     3 | Test file                             |
| unit   | unit_settings.rs                   |   316 | 10008 |     4 | Test file                             |
| unit   | unit_shares.rs                     |  2148 | 78064 |     6 | shares module tests                   |
| unit   | unit_sort.rs                       |   177 |  4031 |     3 | Test file                             |
| unit   | unit_swarm_handler.rs              |   592 | 19804 |     4 | Unit tests for swarm_handler module   |
| unit   | unit_transcript.rs                 |   120 |  3371 |     3 | Test file                             |
| unit   | unit_tui_helpers.rs                |   531 | 17558 |     5 | Unit tests for TUI helpers            |
| unit   | unit_tui_render_state.rs           |   424 | 13470 |     2 | Unit tests for TUI render state       |
| unit   | unit_tui_tabs.rs                   |   333 | 10827 |     3 | Unit tests for TUI tabs               |
| unit   | unit_tui_test_state.rs             |    99 |  3111 |     2 | Unit tests for TUI test state         |
| unit   | unit_types.rs                      |   534 | 17436 |     4 | Unit tests for types module           |
| unit   | unit_web_mod.rs                    |  2527 | 85688 |     9 | Test file                             |

**Total:** 106 test files, 59,501 lines, 2,037,544 characters

## Dart Source Files

| Folder                   | File                              | Depth | Chars | Lines | Testable | Covered | Purpose                          |
|:-------------------------|:----------------------------------|------:|------:|------:|---------:|--------:|---------------------------------:|
| lib                      | main.dart                         |     5 |  3163 |   108 |        - |       - | Flutter app entry point          |
| lib/src/data             | chat_message_ext.dart             |     3 |  2342 |    60 |        - |       - | Hand-written message helpers     |
| lib/src/data             | frb_node_api.dart                 |     5 | 50165 |  1655 |        - |       - | In-process FRB transport         |
| lib/src/data             | http_node_api.dart                |     9 | 94597 |  2953 |        - |       - | WebSocket/HTTP transport         |
| lib/src/data             | location_json.dart                |     5 |  2337 |    60 |        - |       - | Dart source file                 |
| lib/src/data             | node_api.dart                     |     4 | 52419 |  1343 |        - |       - | Transport-agnostic node API      |
| lib/src/data             | node_transport.dart               |     4 |  3390 |   105 |        - |       - | Duplex transport abstraction     |
| lib/src/data             | shares_json.dart                  |     5 |  3822 |   106 |        - |       - | Dart source file                 |
| lib/src/rust/api         | identity.dart                     |     3 |  9444 |   243 |        - |       - | Dart source file                 |
| lib/src/rust/api         | interop.dart                      |     5 |  4481 |   151 |        - |       - | Dart source file                 |
| lib/src/rust/api         | location.dart                     |     2 |  6851 |   186 |        - |       - | Dart source file                 |
| lib/src/rust/api         | messaging.dart                    |     5 | 15671 |   433 |        - |       - | Dart source file                 |
| lib/src/rust/api         | node.dart                         |     3 | 10524 |   268 |        - |       - | Dart source file                 |
| lib/src/rust/api/notices | friend.dart                       |     3 |  3953 |    94 |        - |       - | Dart source file                 |
| lib/src/rust/api/notices | message.dart                      |     4 |  3087 |    76 |        - |       - | Dart source file                 |
| lib/src/rust/api/notices | share.dart                        |     3 | 10871 |   264 |        - |       - | Dart source file                 |
| lib/src/rust/api         | notices.dart                      |     3 |  9421 |   227 |        - |       - | Dart source file                 |
| lib/src/rust/api         | shares.dart                       |     5 | 17154 |   524 |        - |       - | Dart source file                 |
| lib/src/rust             | api.dart                          |     0 |   209 |     7 |        - |       - | FRB API bindings (generated)     |
| lib/src/rust             | connected.dart                    |     5 |  1602 |    50 |        - |       - | Dart source file                 |
| lib/src/rust             | direct_invite.dart                |     5 |  2421 |    84 |        - |       - | Dart source file                 |
| lib/src/rust             | frb_generated.dart                |     6 | 435797 | 14329 |        - |       - | flutter_rust_bridge codegen      |
| lib/src/rust             | frb_generated.io.dart             |     3 | 38052 |  1583 |        - |       - | FRB IO bindings (generated)      |
| lib/src/rust             | frb_generated.web.dart            |     2 | 37972 |  1583 |        - |       - | FRB web bindings (generated)     |
| lib/src/rust/location    | track.dart                        |     5 |  2793 |    89 |        - |       - | Dart source file                 |
| lib/src/rust             | location.dart                     |     5 |  3737 |   118 |        - |       - | Dart source file                 |
| lib/src/rust             | mobile_api.dart                   |     5 | 22922 |   671 |        - |       - | Mobile API bindings (generated)  |
| lib/src/rust             | mobile_node.dart                  |     5 | 19360 |   619 |        - |       - | Mobile node bindings (generated) |
| lib/src/rust/net_diag    | quality.dart                      |     5 |  2256 |    71 |        - |       - | Dart source file                 |
| lib/src/rust             | net_diag.dart                     |     5 |  8696 |   272 |        - |       - | Dart source file                 |
| lib/src/rust             | network_config.dart               |     5 |  1183 |    44 |        - |       - | Dart source file                 |
| lib/src/rust             | notifications.dart                |     5 |  2233 |    77 |        - |       - | Dart source file                 |
| lib/src/rust             | reactions.dart                    |     5 |  1114 |    38 |        - |       - | Dart source file                 |
| lib/src/rust             | reply.dart                        |     5 |  1698 |    48 |        - |       - | Dart source file                 |
| lib/src/rust             | settings.dart                     |     5 |  1839 |    57 |        - |       - | Settings screen                  |
| lib/src/rust             | shares.dart                       |     5 |  4406 |   160 |        - |       - | Dart source file                 |
| lib/src/rust             | theme.dart                        |     5 |  1852 |    69 |        - |       - | Dart source file                 |
| lib/src/screens          | broadcast_chat.dart               |    14 |  6958 |   196 |        - |       - | Dart source file                 |
| lib/src/screens          | call_screen.dart                  |     9 | 16054 |   499 |        - |       - | Call overlay screen              |
| lib/src/screens          | chat_search_dialog.dart           |    11 |  3040 |    94 |        - |       - | Dart source file                 |
| lib/src/screens          | contact_list.dart                 |    13 | 28212 |   850 |        - |       - | Contacts roster screen           |
| lib/src/screens          | contact_nickname_dialog.dart      |     9 |  3487 |   115 |        - |       - | Dart source file                 |
| lib/src/screens          | dm_chat.dart                      |     8 | 31638 |   878 |        - |       - | Direct-message chat screen       |
| lib/src/screens          | dm_chat_location.dart             |     6 |  3184 |    96 |        - |       - | Dart source file                 |
| lib/src/screens          | group_chat.dart                   |     8 | 19673 |   566 |        - |       - | Group chat screen                |
| lib/src/screens          | group_list.dart                   |     9 |  9335 |   310 |        - |       - | Group list screen                |
| lib/src/screens          | home.dart                         |    10 | 50800 |  1443 |        - |       - | App shell & broadcast chat       |
| lib/src/screens          | home_incoming.dart                |     4 |  2191 |    73 |        - |       - | Dart source file                 |
| lib/src/screens          | home_navigation.dart              |    10 | 14843 |   397 |        - |       - | Dart source file                 |
| lib/src/screens          | home_swarm_events.dart            |    11 |  8893 |   232 |        - |       - | Dart source file                 |
| lib/src/screens          | identity_prompts.dart             |     6 |  3089 |    96 |        - |       - | Dart source file                 |
| lib/src/screens          | location_share.dart               |    10 | 14445 |   446 |        - |       - | Dart source file                 |
| lib/src/screens          | location_track.dart               |    13 |  8111 |   262 |        - |       - | Dart source file                 |
| lib/src/screens          | log_tab.dart                      |    10 |  5108 |   175 |        - |       - | Log tab screen                   |
| lib/src/screens          | message_bubble.dart               |     9 | 11314 |   344 |        - |       - | Dart source file                 |
| lib/src/screens          | message_chat_body.dart            |     9 | 11624 |   348 |        - |       - | Dart source file                 |
| lib/src/screens          | message_input_bar.dart            |    13 |  6656 |   194 |        - |       - | Dart source file                 |
| lib/src/screens          | messages.dart                     |     6 | 17403 |   537 |        - |       - | Shared chat widgets              |
| lib/src/screens          | messages_bubble_widgets.dart      |    11 |  9268 |   326 |        - |       - | Dart source file                 |
| lib/src/screens          | nav_bar.dart                      |     3 |  1252 |    34 |        - |       - | Tab navigation bar               |
| lib/src/screens          | peer_info.dart                    |     9 | 18099 |   529 |        - |       - | Peer Info screen                 |
| lib/src/screens          | peer_nickname_dialog.dart         |     9 |  2641 |    91 |        - |       - | Dart source file                 |
| lib/src/screens          | settings.dart                     |    13 | 52783 |  1602 |        - |       - | Settings screen                  |
| lib/src/screens          | settings_dialogs.dart             |    11 |  5926 |   187 |        - |       - | Dart source file                 |
| lib/src/screens          | settings_network_peer_dialog.dart |    10 |  4098 |   148 |        - |       - | Dart source file                 |
| lib/src/screens          | settings_sections.dart            |    14 | 13728 |   406 |        - |       - | Dart source file                 |
| lib/src/screens          | share_detail.dart                 |    11 | 37026 |  1125 |        - |       - | Dart source file                 |
| lib/src/screens          | share_detail_dialogs.dart         |    10 |  7491 |   249 |        - |       - | Dart source file                 |
| lib/src/screens          | share_discovery.dart              |    11 |  9012 |   277 |        - |       - | Dart source file                 |
| lib/src/screens          | share_list.dart                   |    16 | 13790 |   406 |        - |       - | Dart source file                 |
| lib/src/screens          | share_network.dart                |    11 |  5959 |   178 |        - |       - | Dart source file                 |
| lib/src/screens          | share_publish.dart                |     9 | 12842 |   395 |        - |       - | Dart source file                 |
| lib/src/util             | attachments.dart                  |     4 |  3656 |    92 |        - |       - | File picker & opener seams       |
| lib/src/util             | blocklist.dart                    |     2 |   755 |    19 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio.dart                   |     4 |  4139 |   104 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio_device.dart            |     2 |   436 |    11 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio_platform.dart          |     1 |  1006 |    31 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio_platform_android.dart  |     4 |  3895 |   102 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio_platform_linux.dart    |     4 |  5524 |   191 |        - |       - | Dart source file                 |
| lib/src/util             | call_audio_platform_web.dart      |     5 |  7096 |   192 |        - |       - | Dart source file                 |
| lib/src/util             | chat_export.dart                  |     3 |  2104 |    58 |        - |       - | Dart source file                 |
| lib/src/util             | chat_placeholders.dart            |     3 |   779 |    17 |        - |       - | Rust-owned chat placeholders     |
| lib/src/util             | contact_filter.dart               |     3 |   769 |    20 |        - |       - | Dart source file                 |
| lib/src/util             | event_bus.dart                    |     1 |  2058 |    51 |        - |       - | Node event fan-out               |
| lib/src/util             | invite_qr_scanner.dart            |     6 |  2205 |    70 |        - |       - | Dart source file                 |
| lib/src/util             | location.dart                     |     3 |  5814 |   167 |        - |       - | Dart source file                 |
| lib/src/util             | location_device.dart              |     2 |   795 |    17 |        - |       - | Dart source file                 |
| lib/src/util             | location_device_io.dart           |     5 |  4004 |   119 |        - |       - | Dart source file                 |
| lib/src/util             | location_device_web.dart          |     6 |  6872 |   208 |        - |       - | Dart source file                 |
| lib/src/util             | location_export.dart              |     2 |  1230 |    35 |        - |       - | Dart source file                 |
| lib/src/util             | location_session.dart             |     7 | 12925 |   388 |        - |       - | Dart source file                 |
| lib/src/util             | notifications.dart                |     3 |  7063 |   203 |        - |       - | Dart source file                 |
| lib/src/util             | notifications_platform.dart       |     3 |  3158 |   103 |        - |       - | Dart source file                 |
| lib/src/util             | notifications_platform_web.dart   |     3 |  2742 |    65 |        - |       - | Dart source file                 |
| lib/src/util             | reply.dart                        |     4 |  3313 |    92 |        - |       - | Dart source file                 |
| lib/src/util             | share_folders.dart                |     1 |  1171 |    29 |        - |       - | Dart source file                 |
| lib/src/util             | share_peers.dart                  |     3 |  2803 |    77 |        - |       - | Dart source file                 |
| lib/src/util             | text_prompt_dialog.dart           |     7 |  3365 |   120 |        - |       - | Dart source file                 |
| lib/src/util             | theme.dart                        |     2 |  1833 |    54 |        - |       - | Dart source file                 |
| lib/src/util             | thumbnail_image.dart              |     2 |   309 |     6 |        - |       - | Dart source file                 |
| lib/src/util             | thumbnail_image_io.dart           |     4 |   564 |    19 |        - |       - | Dart source file                 |
| lib/src/util             | thumbnail_image_web.dart          |     1 |   297 |     9 |        - |       - | Dart source file                 |
| lib/src/util             | ui_utils.dart                     |     3 |  3698 |   109 |        - |       - | Shared formatting & env helpers  |
| lib/src/util             | web_audio.dart                    |     4 |  1794 |    53 |        - |       - | Dart source file                 |

**Total:** 104 files, 45,760 lines, 1,461,979 characters

## Dart Test Files

| Folder       | File                                    | Lines | Chars | Depth | Description                           |
|:-------------|:----------------------------------------|------:|------:|------:|--------------------------------------:|
| test/helpers | fake_node_api.dart                      |  3201 | 105634 |     6 | In-memory node fake                   |
| test/unit    | api_test.dart                           |    32 |   895 |     4 | Dart API layer unit tests             |
| test/unit    | attachments_test.dart                   |   129 |  4028 |     5 | Attachment helper tests               |
| test/unit    | blocklist_test.dart                     |    47 |  1429 |     4 | Dart test file                        |
| test/unit    | call_audio_android_test.dart            |   187 |  5583 |     6 | Dart test file                        |
| test/unit    | call_audio_linux_test.dart              |   114 |  3732 |     7 | Dart test file                        |
| test/unit    | call_audio_test.dart                    |    96 |  3495 |     5 | Dart test file                        |
| test/unit    | chat_placeholder_fallback_test.dart     |    12 |   516 |     2 | Dart test file                        |
| test/unit    | chat_placeholders_test.dart             |    18 |   704 |     2 | Dart test file                        |
| test/unit    | contact_filter_test.dart                |    82 |  1859 |     4 | Dart test file                        |
| test/unit    | contact_placeholder_fallback_test.dart  |    19 |   876 |     2 | Dart test file                        |
| test/unit    | dht_mode_fallback_test.dart             |    21 |   847 |     2 | Dart test file                        |
| test/unit    | fake_node_api_test.dart                 |   615 | 16757 |     5 | Dart test file                        |
| test/unit    | group_placeholder_fallback_test.dart    |    11 |   310 |     3 | Dart test file                        |
| test/unit    | http_node_api_contact_filter_test.dart  |    22 |   833 |     3 | Dart test file                        |
| test/unit    | http_node_api_network_details_test.dart |   109 |  3765 |     5 | Dart test file                        |
| test/unit    | http_node_api_test.dart                 |  1601 | 52957 |    10 | Web transport wire-contract tests     |
| test/unit    | location_session_test.dart              |   488 | 14981 |     6 | Dart test file                        |
| test/unit    | location_test.dart                      |   201 |  6830 |     6 | Dart test file                        |
| test/unit    | notice_test.dart                        |    20 |   548 |     3 | Dart test file                        |
| test/unit    | notifications_test.dart                 |   117 |  4343 |     5 | Dart test file                        |
| test/unit    | reply_sender_label_fallback_test.dart   |    55 |  1217 |     4 | Dart test file                        |
| test/unit    | share_empty_state_fallback_test.dart    |    67 |  2526 |     3 | Dart test file                        |
| test/unit    | shares_json_test.dart                   |    29 |   966 |     3 | Dart test file                        |
| test/unit    | ui_utils_test.dart                      |    70 |  2330 |     4 | Dart test file                        |
| test/util    | contact_filter_test.dart                |   173 |  4809 |     5 | Dart test file                        |
| test/util    | event_bus_test.dart                     |    70 |  1892 |     3 | Dart test file                        |
| test/util    | linux_desktop_integration_test.dart     |   101 |  3594 |     6 | Dart test file                        |
| test/util    | location_utils_test.dart                |    73 |  2002 |     5 | Dart test file                        |
| test/util    | name_origin_test.dart                   |    65 |  2027 |     4 | Dart test file                        |
| test/util    | notifications_delivery_linux_test.dart  |   135 |  4481 |     6 | Dart test file                        |
| test/util    | notifications_platform_linux_test.dart  |   122 |  3820 |     5 | Dart test file                        |
| test/util    | receipt_kind_test.dart                  |    26 |   786 |     3 | Dart test file                        |
| test/util    | reply_test.dart                         |   339 |  8978 |     7 | Dart test file                        |
| test/util    | share_peers_test.dart                   |   163 |  5058 |     7 | Dart test file                        |
| test/util    | short_id_tail_test.dart                 |    16 |   486 |     3 | Dart test file                        |
| test/widget  | attachment_chip_test.dart               |    91 |  2630 |     7 | Attachment chip widget tests          |
| test/widget  | broadcast_chat_test.dart                |   399 | 12860 |    12 | Dart test file                        |
| test/widget  | call_screen_test.dart                   |   741 | 22445 |    12 | Call screen widget tests              |
| test/widget  | chat_search_test.dart                   |   171 |  5952 |     6 | Dart test file                        |
| test/widget  | contact_list_test.dart                  |  1120 | 37194 |     7 | Contacts roster widget tests          |
| test/widget  | device_binding_test.dart                |    75 |  2138 |     3 | Device-binding prompt tests           |
| test/widget  | dm_chat_session_test.dart               |  1066 | 33290 |     6 | Dart test file                        |
| test/widget  | friend_request_test.dart                |   289 |  9160 |     6 | Dart test file                        |
| test/widget  | group_chat_session_test.dart            |   967 | 29705 |     6 | Dart test file                        |
| test/widget  | group_list_test.dart                    |   258 |  8041 |     5 | Group list widget tests               |
| test/widget  | home_broadcast_send_failure_test.dart   |   161 |  5272 |     4 | Dart test file                        |
| test/widget  | home_call_invite_test.dart              |    46 |  1407 |     4 | Dart test file                        |
| test/widget  | home_contact_nickname_test.dart         |   101 |  3475 |     5 | Dart test file                        |
| test/widget  | home_device_binding_prompt_test.dart    |    69 |  2139 |     4 | Dart test file                        |
| test/widget  | home_device_binding_received_test.dart  |    42 |  1258 |     4 | Dart test file                        |
| test/widget  | home_last_connection_test.dart          |   110 |  3857 |     5 | Dart test file                        |
| test/widget  | home_roster_refresh_test.dart           |   388 | 11052 |     6 | Dart test file                        |
| test/widget  | home_share_delete_test.dart             |   226 |  7699 |     6 | Dart test file                        |
| test/widget  | home_share_folder_test.dart             |   228 |  8442 |     9 | Dart test file                        |
| test/widget  | location_share_test.dart                |   254 |  8212 |     4 | Dart test file                        |
| test/widget  | location_track_test.dart                |   193 |  6034 |     4 | Dart test file                        |
| test/widget  | log_tab_test.dart                       |   241 |  8171 |     5 | Dart test file                        |
| test/widget  | message_input_bar_test.dart             |    60 |  1986 |     7 | Dart test file                        |
| test/widget  | messages_test.dart                      |  3719 | 112944 |    10 | Chat widget tests                     |
| test/widget  | peer_info_test.dart                     |   535 | 16104 |     9 | Peer Info widget tests                |
| test/widget  | public_dht_test.dart                    |   268 |  8104 |     9 | Dart test file                        |
| test/widget  | settings_dial_peer_test.dart            |   152 |  4838 |     6 | Dart test file                        |
| test/widget  | settings_direct_invite_test.dart        |   318 | 11031 |     4 | Dart test file                        |
| test/widget  | settings_network_peers_test.dart        |   156 |  4975 |     4 | Dart test file                        |
| test/widget  | settings_test.dart                      |  1145 | 35242 |     6 | Settings widget tests                 |
| test/widget  | share_discovery_test.dart               |   300 |  9560 |     6 | Dart test file                        |
| test/widget  | share_flow_test.dart                    |   165 |  5223 |     9 | Dart test file                        |
| test/widget  | share_list_test.dart                    |  1636 | 50205 |     9 | Dart test file                        |
| test/widget  | share_network_test.dart                 |   305 |  9227 |     7 | Dart test file                        |
| test/widget  | share_publish_test.dart                 |   539 | 16414 |     6 | Dart test file                        |
| test/widget  | share_upload_test.dart                  |   247 |  7600 |     9 | Dart test file                        |
| test         | widget_test.dart                        |    21 |   624 |     2 | Widget smoke tests                    |

**Total:** 73 test files, 25,448 lines, 800,404 characters

## Kotlin Source Files

| Folder                      | File                    | Depth | Chars | Lines | Testable | Covered | Purpose                                      |
|:----------------------------|:------------------------|------:|------:|------:|---------:|--------:|---------------------------------------------:|
| com/example/p2p_app_flutter | CallAudio.kt            |     6 | 10250 |   286 |        - |       - | Kotlin source file                           |
| com/example/p2p_app_flutter | LocationSensor.kt       |     7 | 17099 |   442 |        - |       - | Kotlin source file                           |
| com/example/p2p_app_flutter | MainActivity.kt         |     5 |  4694 |   126 |        - |       - | Flutter activity & method channel bridge     |
| com/example/p2p_app_flutter | MessageNotifications.kt |     4 |  3431 |    85 |        - |       - | Kotlin source file                           |
| com/example/p2p_app_flutter | P2pForegroundService.kt |     4 |  4282 |   127 |        - |       - | Foreground service for background networking |

**Total:** 5 files, 1,066 lines, 39,756 characters

## Kotlin Test Files

| Folder                      | File                           | Lines | Chars | Depth | Description                           |
|:----------------------------|:-------------------------------|------:|------:|------:|--------------------------------------:|
| com/example/p2p_app_flutter | CallAudioTest.kt               |    51 |  1765 |     3 | Kotlin test file                      |
| com/example/p2p_app_flutter | LocationSensorTest.kt          |   105 |  3771 |     5 | Kotlin test file                      |
| com/example/p2p_app_flutter | MainActivityTest.kt            |    80 |  2878 |     3 | MainActivity unit tests               |
| com/example/p2p_app_flutter | P2pForegroundServiceTest.kt    |    99 |  3093 |     3 | ForegroundService unit tests          |

**Total:** 4 test files, 335 lines, 11,507 characters
