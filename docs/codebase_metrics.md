# Codebase Metrics

## Summary

| Metric                |                Value |
|:----------------------|:---------------------|
| Total Rust Files      |                  119 |
| Total Rust Lines      |               56,932 |
| Total Rust Chars      |            2,168,673 |
| Avg Lines/Rust File   |                  478 |
| Avg Chars/Rust File   |               18,224 |
| Total Dart Files      |                   73 |
| Total Dart Lines      |               36,903 |
| Total Dart Chars      |            1,179,031 |
| Avg Lines/Dart File   |                  505 |
| Avg Chars/Dart File   |               16,151 |
| Covered Dart Lines    | 5,728 / 12,545 (46%) |
| Total Kotlin Files    |                    5 |
| Total Kotlin Lines    |                1,066 |
| Total Kotlin Chars    |               39,756 |
| Avg Lines/Kotlin File |                  213 |
| Avg Chars/Kotlin File |                7,951 |

**Grand Total:** 197 files, 94,901 lines, 3,387,460 characters

## Rust Source Files

| Folder                  | File                   | Depth | Chars | Lines | Testable | Covered | Purpose                                            |
|:------------------------|:-----------------------|------:|------:|------:|---------:|--------:|---------------------------------------------------:|
| /                       | build.rs               |     5 |  4068 |   117 |        - |       - | Build script                                       |
| src                     | behavior.rs            |     6 | 37997 |   937 |        - |       - | Network behavior definitions                       |
| src                     | blocklist.rs           |     2 |  4185 |   110 |        - |       - | Source file                                        |
| src                     | call_media.rs          |     3 |  8134 |   227 |        - |       - | Source file                                        |
| src                     | calls.rs               |     3 |  3262 |    90 |        - |       - | Call session state machine (signaling)             |
| src                     | clipboard.rs           |     3 |  3617 |    98 |        - |       - | Source file                                        |
| src                     | connected.rs           |     3 |  4721 |   137 |        - |       - | Connected peers tracking & monitoring              |
| src                     | contacts.rs            |     4 | 16007 |   448 |        - |       - | Canonical contacts-roster model                    |
| src                     | db.rs                  |     5 | 29502 |   758 |        - |       - | Database connection & identity mgmt                |
| src                     | db_encryption.rs       |     4 | 22684 |   668 |        - |       - | Source file                                        |
| src                     | dht_routing_cache.rs   |     4 |  7458 |   247 |        - |       - | Source file                                        |
| src                     | direct_invite.rs       |     4 | 15732 |   419 |        - |       - | Source file                                        |
| src                     | dm_outbox.rs           |     3 |  5265 |   142 |        - |       - | Source file                                        |
| src                     | e2e.rs                 |     4 | 16740 |   410 |        - |       - | Source file                                        |
| src                     | file_transfer.rs       |     5 | 20140 |   507 |        - |       - | Source file                                        |
| src                     | files.rs               |     6 | 31264 |   813 |        - |       - | Content-addressed attachment store                 |
| src                     | fmt.rs                 |     4 | 32381 |  1012 |        - |       - | Formatting & display utilities                     |
| src                     | frb_generated.rs       |     6 | 424432 | 10265 |        - |       - | flutter_rust_bridge codegen                        |
| src                     | friend_request.rs      |     6 | 25580 |   704 |        - |       - | Source file                                        |
| src                     | groups.rs              |     3 | 24300 |   650 |        - |       - | Group management & persistence                     |
| src                     | identity.rs            |     4 | 32890 |   863 |        - |       - | Users, account keys & device bindings              |
| src                     | lib.rs                 |     1 |  7384 |   202 |        - |       - | Module declarations & re-exports                   |
| src                     | location.rs            |     5 | 31067 |   842 |        - |       - | Source file                                        |
| src                     | logging.rs             |     5 | 15098 |   450 |        - |       - | Logging utilities & setup                          |
| src                     | messages.rs            |     5 | 24974 |   630 |        - |       - | Message persistence & retrieval                    |
| src                     | mobile_api.rs          |     4 | 25039 |   685 |        - |       - | Mobile FRB API surface                             |
| src                     | mobile_node.rs         |     6 | 50636 |  1259 |        - |       - | Mobile node lifecycle & swarm                      |
| src                     | net_diag.rs            |     4 | 28444 |   789 |        - |       - | Source file                                        |
| src                     | network.rs             |     3 |  2655 |    84 |        - |       - | Network size classification                        |
| src                     | network_config.rs      |     3 |  7751 |   216 |        - |       - | Source file                                        |
| src                     | nickname.rs            |     5 | 15835 |   422 |        - |       - | Nickname management                                |
| src                     | notifications.rs       |     3 | 10739 |   300 |        - |       - | Source file                                        |
| src                     | peer_lookup.rs         |     5 |  3246 |    88 |        - |       - | Source file                                        |
| src                     | peers.rs               |     4 | 11161 |   313 |        - |       - | Peer management & tracking                         |
| src                     | reactions.rs           |     5 | 17802 |   474 |        - |       - | Source file                                        |
| src                     | relay.rs               |     5 |  3764 |    95 |        - |       - | Source file                                        |
| src                     | reply.rs               |     4 |  7747 |   206 |        - |       - | Source file                                        |
| src                     | settings.rs            |     4 | 16403 |   439 |        - |       - | Source file                                        |
| src                     | shares.rs              |     6 | 49839 |  1317 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src                     | shares_json.rs         |     4 |  8316 |   248 |        - |       - | Source file                                        |
| src                     | sort.rs                |     3 |  2787 |    74 |        - |       - | Source file                                        |
| src                     | swarm_handler.rs       |     6 | 71767 |  1932 |        - |       - | Network event translation                          |
| src                     | theme.rs               |     4 |  7021 |   231 |        - |       - | Source file                                        |
| src                     | transcript.rs          |     3 |  2589 |    71 |        - |       - | Source file                                        |
| src                     | tui_helpers.rs         |     5 | 20442 |   628 |        - |       - | TUI helper functions & utilities                   |
| src                     | tui_render_state.rs    |     4 | 32614 |   836 |        - |       - | TUI render state & tab content                     |
| src                     | tui_tabs.rs            |     6 | 12036 |   346 |        - |       - | Tab management & navigation                        |
| src                     | types.rs               |     4 | 26710 |   682 |        - |       - | Event & command type defs                          |
| src/api                 | location.rs            |     2 |  5408 |   145 |        - |       - | Source file                                        |
| src/api                 | mod.rs                 |     3 | 58696 |  1666 |        - |       - | FRB API surface                                    |
| src/bin                 | p2p_chat.rs            |     7 |  8639 |   243 |        - |       - | CLI chat application                               |
| src/bin                 | p2p_chat_server.rs     |     4 |  5335 |   150 |        - |       - | Headless node + web server entry point             |
| src/bin                 | p2p_chat_tui.rs        |     6 | 14415 |   401 |        - |       - | Main TUI application entry point                   |
| src/bin/tui             | call_actions.rs        |     4 |  8227 |   233 |        - |       - | Source file                                        |
| src/bin/tui             | call_audio.rs          |     6 | 19279 |   540 |        - |       - | Source file                                        |
| src/bin/tui             | click_handlers.rs      |     5 | 28876 |   705 |        - |       - | Click handlers & index mapping                     |
| src/bin/tui             | command_events.rs      |     5 | 22078 |   567 |        - |       - | Source file                                        |
| src/bin/tui             | command_processor.rs   |     6 |  2954 |    82 |        - |       - | Event routing & state updates                      |
| src/bin/tui             | contact_actions.rs     |     7 |  8567 |   230 |        - |       - | Source file                                        |
| src/bin/tui             | contacts.rs            |     8 | 12530 |   298 |        - |       - | Canonical contacts-roster model                    |
| src/bin/tui             | creation.rs            |     4 |  8297 |   213 |        - |       - | Source file                                        |
| src/bin/tui             | discovery.rs           |     4 |  3882 |   108 |        - |       - | Source file                                        |
| src/bin/tui             | early_out.rs           |     3 |  6331 |   157 |        - |       - | Source file                                        |
| src/bin/tui             | editing.rs             |     6 |  6325 |   149 |        - |       - | Source file                                        |
| src/bin/tui             | event_appliers.rs      |     4 | 14729 |   431 |        - |       - | Source file                                        |
| src/bin/tui             | grants.rs              |     5 |  7473 |   205 |        - |       - | Source file                                        |
| src/bin/tui             | group_actions.rs       |     5 |  3206 |    78 |        - |       - | Source file                                        |
| src/bin/tui             | init.rs                |     4 |  4274 |   124 |        - |       - | Source file                                        |
| src/bin/tui             | input_processor.rs     |     7 | 20577 |   515 |        - |       - | Input event routing & processing                   |
| src/bin/tui             | key_probe.rs           |     5 |  6907 |   197 |        - |       - | Keyboard enhancement probe                         |
| src/bin/tui             | keys.rs                |     3 |  3734 |   108 |        - |       - | Source file                                        |
| src/bin/tui             | location_export.rs     |     5 | 20918 |   557 |        - |       - | Source file                                        |
| src/bin/tui             | main_loop.rs           |     6 | 16855 |   433 |        - |       - | Task orchestration & async                         |
| src/bin/tui             | manifest.rs            |     4 | 10437 |   282 |        - |       - | Source file                                        |
| src/bin/tui             | message_actions.rs     |     5 | 11514 |   286 |        - |       - | Source file                                        |
| src/bin/tui             | message_handlers.rs    |     5 | 23015 |   696 |        - |       - | Message sending logic                              |
| src/bin/tui             | mod.rs                 |     0 |   230 |    13 |        - |       - | Module declarations                                |
| src/bin/tui             | navigation_actions.rs  |     5 | 13071 |   315 |        - |       - | Source file                                        |
| src/bin/tui             | nickname_actions.rs    |     5 |  9210 |   240 |        - |       - | Source file                                        |
| src/bin/tui             | peer_lookup_actions.rs |     3 |  5076 |   136 |        - |       - | Source file                                        |
| src/bin/tui             | peer_trust_actions.rs  |     5 |  6806 |   173 |        - |       - | Source file                                        |
| src/bin/tui             | peers.rs               |     5 |  3134 |    90 |        - |       - | Peer management & tracking                         |
| src/bin/tui             | prompt_actions.rs      |     5 |  7813 |   220 |        - |       - | Source file                                        |
| src/bin/tui             | prompts.rs             |     4 | 18713 |   487 |        - |       - | Source file                                        |
| src/bin/tui             | scroll_handlers.rs     |     4 | 23166 |   625 |        - |       - | Scroll & hover-aware navigation                    |
| src/bin/tui             | settings_actions.rs    |     4 |  7932 |   187 |        - |       - | Source file                                        |
| src/bin/tui             | shares.rs              |     4 | 19443 |   469 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/bin/tui             | state.rs               |     4 | 35084 |   773 |        - |       - | Shared application state                           |
| src/bin/tui             | transcript.rs          |     7 | 23076 |   574 |        - |       - | Source file                                        |
| src/bin/tui/render_loop | layout.rs              |     5 |  5150 |   129 |        - |       - | UI layout component rendering                      |
| src/bin/tui/render_loop | mod.rs                 |     6 | 19128 |   475 |        - |       - | Render loop orchestration (60 FPS)                 |
| src/generated           | columns.rs             |     1 |  4561 |   108 |        - |       - | Auto-generated column definitions                  |
| src/generated           | mod.rs                 |     0 |   488 |    11 |        - |       - | Module declarations                                |
| src/generated           | models_insertable.rs   |     1 | 11579 |   329 |        - |       - | Insertable data models                             |
| src/generated           | models_queryable.rs    |     1 | 15156 |   413 |        - |       - | Queryable data models                              |
| src/generated           | schema.rs              |     2 | 10027 |   341 |        - |       - | Database schema (Diesel)                           |
| src/mobile_node         | chat.rs                |     5 |  5363 |   160 |        - |       - | Source file                                        |
| src/mobile_node         | event_json.rs          |     4 | 13305 |   366 |        - |       - | Source file                                        |
| src/mobile_node         | groups.rs              |     4 |  7993 |   203 |        - |       - | Group management & persistence                     |
| src/shares              | apply.rs               |     4 |  7183 |   201 |        - |       - | Source file                                        |
| src/shares              | local_files.rs         |     7 | 15743 |   376 |        - |       - | Source file                                        |
| src/shares              | owners.rs              |     3 |  5677 |   143 |        - |       - | Source file                                        |
| src/swarm_handler       | dm.rs                  |     5 | 17429 |   418 |        - |       - | Source file                                        |
| src/swarm_handler       | groups.rs              |     6 | 15297 |   367 |        - |       - | Group management & persistence                     |
| src/swarm_handler       | shares.rs              |     7 | 13241 |   371 |        - |       - | File shares & folder sync (ACLs, manifests, apply) |
| src/swarm_handler       | signaling.rs           |     6 | 13421 |   354 |        - |       - | Source file                                        |
| src/tui_render          | chat.rs                |     4 |  7860 |   217 |        - |       - | TUI chat & DM pane renderer                        |
| src/tui_render          | groups.rs              |     5 |  5502 |   147 |        - |       - | TUI groups renderer                                |
| src/tui_render          | log.rs                 |     3 |  1153 |    36 |        - |       - | TUI log renderer                                   |
| src/tui_render          | mod.rs                 |     4 | 10042 |   275 |        - |       - | TUI render chrome & dispatch                       |
| src/tui_render          | peer_info.rs           |     3 |  2792 |    76 |        - |       - | TUI peer-info renderer                             |
| src/tui_render          | peers.rs               |     5 | 12618 |   348 |        - |       - | TUI peers-table renderer                           |
| src/tui_render          | settings.rs            |     5 | 20417 |   585 |        - |       - | TUI settings renderer                              |
| src/tui_render          | shares.rs              |     4 |  8683 |   231 |        - |       - | TUI shares renderer                                |
| src/tui_render          | shortcuts.rs           |     3 |  6887 |   105 |        - |       - | TUI shortcuts/help renderer                        |
| src/web                 | location.rs            |     4 |  3350 |    90 |        - |       - | Source file                                        |
| src/web                 | methods.rs             |     5 | 50340 |  1294 |        - |       - | Web JSON method dispatch                           |
| src/web                 | mod.rs                 |     7 | 20645 |   521 |        - |       - | Web server (axum HTTP+WS)                          |
| src/web                 | params.rs              |     3 | 17186 |   660 |        - |       - | Source file                                        |

**Total:** 119 files, 56,932 lines, 2,168,673 characters

## Rust Test Files

| Folder | File                               | Lines | Chars | Depth | Description                           |
|:-------|:-----------------------------------|------:|------:|------:|--------------------------------------:|
| shared | logging_test_utils.rs              |    18 |   877 |     2 | Logging test helpers                  |
| shared | tui_test_state.rs                  |   251 |  7341 |     6 | TUI test state builders               |
| tests  | additional_coverage.rs             |   149 |  4558 |     2 | Additional coverage tests             |
| tests  | behavior.rs                        |   286 |  8620 |     5 | behavior module tests                 |
| tests  | db.rs                              |   245 |  7356 |     3 | database module tests                 |
| tests  | db_selection.rs                    |    73 |  2253 |     3 | Database selection tests              |
| tests  | dht_routing_cache.rs               |   447 | 15785 |     5 | Test file                             |
| tests  | fmt.rs                             |   416 | 11445 |     2 | fmt module tests                      |
| tests  | groups.rs                          |    68 |  2062 |     2 | Test file                             |
| tests  | location_integration.rs            |   379 | 13062 |     4 | Test file                             |
| tests  | logging.rs                         |   335 |  9679 |     3 | logging module tests                  |
| tests  | messages.rs                        |   597 | 19320 |     5 | messages module tests                 |
| tests  | network.rs                         |    49 |  1638 |     1 | network module tests                  |
| tests  | nickname.rs                        |   448 | 14681 |     5 | nickname module tests                 |
| tests  | nickname_display_fallback.rs       |   162 |  6918 |     4 | Test file                             |
| tests  | notice_fmt.rs                      |   144 |  4699 |     2 | Test file                             |
| tests  | p2p_integration.rs                 |  1102 | 39748 |    10 | P2P integration tests                 |
| tests  | peers.rs                           |   317 |  9264 |     4 | peers module tests                    |
| tests  | shared_api_contracts.rs            |    27 |   869 |     1 | Test file                             |
| tests  | swarm_handler.rs                   |  1292 | 44700 |     8 | swarm_handler module tests            |
| tests  | tui_binary_integration.rs          |   312 |  9782 |     3 | TUI binary integration tests          |
| tests  | tui_chat.rs                        |   745 | 24245 |     4 | TUI chat functionality tests          |
| tests  | tui_helpers.rs                     |   437 | 13396 |     3 | TUI helpers tests                     |
| tests  | tui_integration.rs                 |   728 | 25334 |     4 | TUI integration tests                 |
| tests  | tui_render_integration.rs          |  3329 | 119358 |     6 | TUI render integration tests          |
| tests  | tui_tasks.rs                       |   245 |  7811 |     7 | TUI task tests                        |
| tests  | types.rs                           |   336 |  9948 |     2 | types module tests                    |
| unit   | unit_api.rs                        |   269 |  8566 |     4 | Test file                             |
| unit   | unit_behavior.rs                   |   162 |  5516 |     3 | Unit tests for behavior module        |
| unit   | unit_bin_p2p_chat_server.rs        |   129 |  3843 |     2 | Test file                             |
| unit   | unit_bin_tui_click_handlers.rs     |  1176 | 43533 |     4 | Unit tests for TUI click handlers     |
| unit   | unit_bin_tui_command_processor.rs  |  2998 | 101441 |     5 | Unit tests for TUI command processor  |
| unit   | unit_bin_tui_input_processor.rs    | 11420 | 405828 |     6 | Unit tests for TUI input processor    |
| unit   | unit_bin_tui_key_probe.rs          |   138 |  4886 |     3 | Test file                             |
| unit   | unit_bin_tui_main_loop.rs          |   276 |  8401 |     3 | Unit tests for TUI main loop          |
| unit   | unit_bin_tui_message_handlers.rs   |   908 | 30030 |     5 | Unit tests for TUI message handlers   |
| unit   | unit_bin_tui_render_loop_layout.rs |   179 |  6343 |     2 | Test file                             |
| unit   | unit_bin_tui_render_loop_mod.rs    |   686 | 24729 |     4 | Unit tests for TUI render loop        |
| unit   | unit_bin_tui_scroll_handlers.rs    |   981 | 32111 |     4 | Unit tests for TUI scroll handlers    |
| unit   | unit_bin_tui_state.rs              |  2051 | 69461 |     3 | Unit tests for TUI state              |
| unit   | unit_bin_tui_test_helpers.rs       |   240 |  8612 |     5 | Unit tests for TUI test helpers       |
| unit   | unit_blocklist.rs                  |   112 |  3932 |     3 | Test file                             |
| unit   | unit_call_media.rs                 |   147 |  4701 |     3 | Test file                             |
| unit   | unit_calls.rs                      |    90 |  2955 |     1 | calls module tests                    |
| unit   | unit_connected.rs                  |   166 |  5463 |     3 | Unit tests for connected module       |
| unit   | unit_contacts.rs                   |   535 | 17943 |     4 | contacts module tests                 |
| unit   | unit_db.rs                         |   312 |  9860 |     3 | Unit tests for database module        |
| unit   | unit_direct_invite.rs              |   222 |  7365 |     3 | Test file                             |
| unit   | unit_dm_outbox.rs                  |   171 |  5813 |     4 | Test file                             |
| unit   | unit_e2e.rs                        |   353 | 13250 |     3 | Test file                             |
| unit   | unit_file_transfer.rs              |   276 |  9628 |     4 | Test file                             |
| unit   | unit_files.rs                      |   603 | 22666 |     4 | files module tests                    |
| unit   | unit_friend_request.rs             |   571 | 20477 |     4 | Test file                             |
| unit   | unit_groups.rs                     |   649 | 23459 |     5 | Unit tests for groups module          |
| unit   | unit_identity.rs                   |   747 | 29217 |     4 | identity module tests                 |
| unit   | unit_lib.rs                        |   298 |  8790 |     3 | Unit tests for library re-exports/api |
| unit   | unit_location.rs                   |   487 | 16923 |     3 | Test file                             |
| unit   | unit_logging.rs                    |   224 |  5685 |     4 | Unit tests for logging module         |
| unit   | unit_messages.rs                   |   685 | 25897 |     4 | Unit tests for messages module        |
| unit   | unit_mobile_api.rs                 |   701 | 22320 |     3 | Test file                             |
| unit   | unit_mobile_node.rs                |  1293 | 41541 |     4 | Test file                             |
| unit   | unit_net_diag.rs                   |   523 | 17181 |     3 | Test file                             |
| unit   | unit_network.rs                    |    71 |  2411 |     2 | Unit tests for network module         |
| unit   | unit_network_config.rs             |   167 |  5564 |     4 | Test file                             |
| unit   | unit_nickname.rs                   |   297 | 10762 |     4 | Unit tests for nickname module        |
| unit   | unit_peer_lookup.rs                |    85 |  2710 |     5 | Test file                             |
| unit   | unit_peers.rs                      |   113 |  3428 |     3 | Unit tests for peers module           |
| unit   | unit_relay.rs                      |    51 |  1450 |     2 | Test file                             |
| unit   | unit_reply.rs                      |   230 |  8222 |     3 | Test file                             |
| unit   | unit_settings.rs                   |   279 |  8759 |     4 | Test file                             |
| unit   | unit_shares.rs                     |  2146 | 77974 |     6 | shares module tests                   |
| unit   | unit_sort.rs                       |   123 |  2770 |     3 | Test file                             |
| unit   | unit_swarm_handler.rs              |   582 | 19438 |     4 | Unit tests for swarm_handler module   |
| unit   | unit_transcript.rs                 |   120 |  3371 |     3 | Test file                             |
| unit   | unit_tui_helpers.rs                |   531 | 17558 |     5 | Unit tests for TUI helpers            |
| unit   | unit_tui_render_state.rs           |   416 | 13173 |     2 | Unit tests for TUI render state       |
| unit   | unit_tui_tabs.rs                   |   333 | 10827 |     3 | Unit tests for TUI tabs               |
| unit   | unit_tui_test_state.rs             |    99 |  3111 |     2 | Unit tests for TUI test state         |
| unit   | unit_types.rs                      |   520 | 16811 |     4 | Unit tests for types module           |
| unit   | unit_web_mod.rs                    |  2458 | 83507 |     9 | Test file                             |

**Total:** 80 test files, 52,336 lines, 1,794,961 characters

## Dart Source Files

| Folder       | File                             | Depth | Chars | Lines | Testable | Covered | Purpose                          |
|:-------------|:---------------------------------|------:|------:|------:|---------:|--------:|---------------------------------:|
| lib          | main.dart                        |     5 |  3163 |   108 |       40 |  50.00% | Flutter app entry point          |
| lib          | chat_message_ext.dart            |     3 |  2342 |    60 |       25 | 100.00% | Hand-written message helpers     |
| lib          | frb_node_api.dart                |     5 | 33600 |  1133 |      394 |  15.48% | In-process FRB transport         |
| lib          | http_node_api.dart               |     8 | 66152 |  2079 |      871 |  48.68% | WebSocket/HTTP transport         |
| lib          | location_json.dart               |     5 |  2270 |    59 |       37 |   0.00% | Dart source file                 |
| lib          | node_api.dart                    |     4 | 31699 |   856 |        1 | 100.00% | Transport-agnostic node API      |
| lib          | node_transport.dart              |     4 |  3390 |   105 |       27 |   0.00% | Duplex transport abstraction     |
| lib          | shares_json.dart                 |     5 |  3822 |   106 |       64 |  93.75% | Dart source file                 |
| lib/src/rust | location.dart                    |     2 |  5607 |   150 |       26 |   0.00% | Dart source file                 |
| lib/src/rust | api.dart                         |     5 | 55505 |  1481 |      382 |  17.80% | FRB API bindings (generated)     |
| lib/src/rust | connected.dart                   |     5 |  1601 |    49 |       10 |  10.00% | Dart source file                 |
| lib/src/rust | direct_invite.dart               |     5 |  2420 |    83 |       24 |   8.33% | Dart source file                 |
| lib/src/rust | frb_generated.dart               |     6 | 320673 | 10419 |     4195 |   0.05% | flutter_rust_bridge codegen      |
| lib/src/rust | frb_generated.io.dart            |     3 | 35792 |  1488 |        5 |   0.00% | FRB IO bindings (generated)      |
| lib/src/rust | frb_generated.web.dart           |     2 | 35712 |  1488 |        - |       - | FRB web bindings (generated)     |
| lib/src/rust | location.dart                    |     5 |  6216 |   198 |       60 |   1.67% | Dart source file                 |
| lib/src/rust | mobile_api.dart                  |     5 | 22047 |   649 |      194 |  13.92% | Mobile API bindings (generated)  |
| lib/src/rust | mobile_node.dart                 |     5 | 17139 |   538 |      166 |   4.22% | Mobile node bindings (generated) |
| lib/src/rust | net_diag.dart                    |     5 |  9269 |   292 |       93 |   2.15% | Dart source file                 |
| lib/src/rust | network_config.dart              |     5 |  1182 |    43 |       10 |  10.00% | Dart source file                 |
| lib/src/rust | notifications.dart               |     5 |  2232 |    76 |       23 |   8.70% | Dart source file                 |
| lib/src/rust | reactions.dart                   |     5 |  1113 |    37 |        9 |  11.11% | Dart source file                 |
| lib/src/rust | reply.dart                       |     5 |  1697 |    47 |        9 |  77.78% | Dart source file                 |
| lib/src/rust | settings.dart                    |     5 |  1838 |    56 |       15 |   6.67% | Settings screen                  |
| lib/src/rust | shares.dart                      |     5 |  4405 |   159 |       42 |  45.24% | Dart source file                 |
| lib/src/rust | theme.dart                       |     5 |  1851 |    68 |       21 |   0.00% | Dart source file                 |
| lib          | call_screen.dart                 |     9 | 16054 |   499 |      184 |  91.85% | Call overlay screen              |
| lib          | contact_list.dart                |    13 | 28218 |   847 |      351 |  97.44% | Contacts roster screen           |
| lib          | dm_chat.dart                     |     8 | 30923 |   867 |      402 |  76.12% | Direct-message chat screen       |
| lib          | group_chat.dart                  |     8 | 16216 |   466 |      226 |  88.05% | Group chat screen                |
| lib          | group_list.dart                  |    10 |  8380 |   276 |      124 |  98.39% | Group list screen                |
| lib          | home.dart                        |    11 | 69957 |  1945 |      881 |  66.17% | App shell & broadcast chat       |
| lib          | identity_prompts.dart            |     6 |  3087 |    96 |       25 | 100.00% | Dart source file                 |
| lib          | location_share.dart              |    10 | 13763 |   429 |      187 |  79.68% | Dart source file                 |
| lib          | location_track.dart              |    13 |  7613 |   248 |      104 |  98.08% | Dart source file                 |
| lib          | log_tab.dart                     |    10 |  4518 |   153 |       71 |  91.55% | Log tab screen                   |
| lib          | messages.dart                    |    13 | 54790 |  1694 |      644 |  96.58% | Shared chat widgets              |
| lib          | nav_bar.dart                     |     3 |  1252 |    34 |        5 | 100.00% | Tab navigation bar               |
| lib          | peer_info.dart                   |     9 | 20648 |   616 |      230 |  92.17% | Peer Info screen                 |
| lib          | settings.dart                    |    14 | 67110 |  2074 |      834 |  88.37% | Settings screen                  |
| lib          | share_detail.dart                |    10 | 38668 |  1176 |      527 |  89.75% | Dart source file                 |
| lib          | share_discovery.dart             |     8 |  6943 |   216 |       84 |  79.76% | Dart source file                 |
| lib          | share_list.dart                  |    12 | 11468 |   340 |      124 |  95.97% | Dart source file                 |
| lib          | share_network.dart               |     8 |  4271 |   137 |       48 | 100.00% | Dart source file                 |
| lib          | share_publish.dart               |     9 | 12457 |   378 |      166 |  92.77% | Dart source file                 |
| lib          | attachments.dart                 |     4 |  3656 |    92 |       25 |  48.00% | File picker & opener seams       |
| lib          | blocklist.dart                   |     2 |   755 |    19 |        6 | 100.00% | Dart source file                 |
| lib          | call_audio.dart                  |     4 |  4139 |   104 |       27 |  96.30% | Dart source file                 |
| lib          | call_audio_device.dart           |     2 |   436 |    11 |        1 | 100.00% | Dart source file                 |
| lib          | call_audio_platform.dart         |     1 |  1006 |    31 |        8 |  37.50% | Dart source file                 |
| lib          | call_audio_platform_android.dart |     4 |  3895 |   102 |       40 | 100.00% | Dart source file                 |
| lib          | call_audio_platform_linux.dart   |     4 |  5524 |   191 |       73 |  86.30% | Dart source file                 |
| lib          | call_audio_platform_web.dart     |     5 |  7096 |   192 |        - |       - | Dart source file                 |
| lib          | chat_placeholders.dart           |     5 |  1006 |    34 |       14 | 100.00% | Rust-owned chat placeholders     |
| lib          | contact_filter.dart              |     3 |   769 |    20 |        8 | 100.00% | Dart source file                 |
| lib          | event_bus.dart                   |     1 |  2058 |    51 |        9 | 100.00% | Node event fan-out               |
| lib          | location.dart                    |     3 |  4274 |   117 |       18 |  66.67% | Dart source file                 |
| lib          | location_device.dart             |     2 |   795 |    17 |        1 | 100.00% | Dart source file                 |
| lib          | location_device_io.dart          |     5 |  4064 |   119 |       40 |  85.00% | Dart source file                 |
| lib          | location_device_web.dart         |     6 |  6872 |   208 |        - |       - | Dart source file                 |
| lib          | location_export.dart             |     2 |  1230 |    35 |        5 |  60.00% | Dart source file                 |
| lib          | location_session.dart            |     7 | 12925 |   388 |      143 |  91.61% | Dart source file                 |
| lib          | notice.dart                      |     2 |   328 |    12 |        2 | 100.00% | Dart source file                 |
| lib          | notifications.dart               |     3 |  7063 |   203 |       48 |  72.92% | Dart source file                 |
| lib          | notifications_platform.dart      |     3 |  3158 |   103 |       14 |  78.57% | Dart source file                 |
| lib          | notifications_platform_web.dart  |     3 |  2742 |    65 |        - |       - | Dart source file                 |
| lib          | reply.dart                       |     4 |  2991 |    80 |       21 | 100.00% | Dart source file                 |
| lib          | share_folders.dart               |     1 |  1171 |    29 |        8 |  25.00% | Dart source file                 |
| lib          | share_peers.dart                 |     3 |  1893 |    47 |       11 | 100.00% | Dart source file                 |
| lib          | text_prompt_dialog.dart          |     7 |  3365 |   120 |       43 |  95.35% | Dart source file                 |
| lib          | theme.dart                       |     2 |  1833 |    54 |        8 |  12.50% | Dart source file                 |
| lib          | ui_utils.dart                    |     3 |  3120 |    88 |       12 |  83.33% | Shared formatting & env helpers  |
| lib          | web_audio.dart                   |     4 |  1794 |    53 |        - |       - | Dart source file                 |

**Total:** 73 files, 36,903 lines, 1,179,031 characters (5728/12545 testable lines covered, 46%)

## Dart Test Files

| Folder  | File                                    | Lines | Chars | Depth | Description                           |
|:--------|:----------------------------------------|------:|------:|------:|--------------------------------------:|
| helpers | fake_node_api.dart                      |  2236 | 72108 |     6 | In-memory node fake                   |
| unit    | api_test.dart                           |    32 |   895 |     4 | Dart API layer unit tests             |
| unit    | attachments_test.dart                   |   129 |  4028 |     5 | Attachment helper tests               |
| unit    | blocklist_test.dart                     |    47 |  1429 |     4 | Dart test file                        |
| unit    | call_audio_android_test.dart            |   187 |  5583 |     6 | Dart test file                        |
| unit    | call_audio_linux_test.dart              |   114 |  3732 |     7 | Dart test file                        |
| unit    | call_audio_test.dart                    |    96 |  3495 |     5 | Dart test file                        |
| unit    | contact_filter_test.dart                |    82 |  1859 |     4 | Dart test file                        |
| unit    | fake_node_api_test.dart                 |   315 |  8912 |     4 | Dart test file                        |
| unit    | http_node_api_contact_filter_test.dart  |    22 |   833 |     3 | Dart test file                        |
| unit    | http_node_api_network_details_test.dart |   109 |  3765 |     5 | Dart test file                        |
| unit    | http_node_api_test.dart                 |  1289 | 42440 |    10 | Web transport wire-contract tests     |
| unit    | location_session_test.dart              |   488 | 14981 |     6 | Dart test file                        |
| unit    | location_test.dart                      |   186 |  6323 |     6 | Dart test file                        |
| unit    | notice_test.dart                        |    20 |   546 |     3 | Dart test file                        |
| unit    | notifications_test.dart                 |   117 |  4343 |     5 | Dart test file                        |
| unit    | shares_json_test.dart                   |    29 |   966 |     3 | Dart test file                        |
| unit    | ui_utils_test.dart                      |    70 |  2330 |     4 | Dart test file                        |
| util    | contact_filter_test.dart                |    81 |  1980 |     5 | Dart test file                        |
| util    | event_bus_test.dart                     |    70 |  1892 |     3 | Dart test file                        |
| util    | linux_desktop_integration_test.dart     |   101 |  3594 |     6 | Dart test file                        |
| util    | name_origin_test.dart                   |    65 |  2027 |     4 | Dart test file                        |
| util    | notifications_delivery_linux_test.dart  |   135 |  4481 |     6 | Dart test file                        |
| util    | notifications_platform_linux_test.dart  |   122 |  3820 |     5 | Dart test file                        |
| util    | reply_test.dart                         |   339 |  8978 |     7 | Dart test file                        |
| widget  | attachment_chip_test.dart               |    91 |  2630 |     7 | Attachment chip widget tests          |
| widget  | broadcast_chat_test.dart                |   329 | 10507 |    12 | Dart test file                        |
| widget  | call_screen_test.dart                   |   741 | 22445 |    12 | Call screen widget tests              |
| widget  | contact_list_test.dart                  |  1078 | 35679 |     7 | Contacts roster widget tests          |
| widget  | device_binding_test.dart                |    75 |  2138 |     3 | Device-binding prompt tests           |
| widget  | dm_chat_session_test.dart               |   983 | 30758 |     6 | Dart test file                        |
| widget  | friend_request_test.dart                |   289 |  9160 |     6 | Dart test file                        |
| widget  | group_chat_session_test.dart            |   962 | 29578 |     6 | Dart test file                        |
| widget  | group_list_test.dart                    |   258 |  8035 |     5 | Group list widget tests               |
| widget  | home_broadcast_send_failure_test.dart   |   161 |  5272 |     4 | Dart test file                        |
| widget  | home_call_invite_test.dart              |    46 |  1407 |     4 | Dart test file                        |
| widget  | home_contact_nickname_test.dart         |   101 |  3475 |     5 | Dart test file                        |
| widget  | home_device_binding_prompt_test.dart    |    69 |  2139 |     4 | Dart test file                        |
| widget  | home_device_binding_received_test.dart  |    42 |  1258 |     4 | Dart test file                        |
| widget  | home_last_connection_test.dart          |   110 |  3857 |     5 | Dart test file                        |
| widget  | home_roster_refresh_test.dart           |   388 | 11052 |     6 | Dart test file                        |
| widget  | home_share_delete_test.dart             |   232 |  7816 |     6 | Dart test file                        |
| widget  | home_share_folder_test.dart             |   228 |  8442 |     9 | Dart test file                        |
| widget  | location_share_test.dart                |   188 |  5999 |     4 | Dart test file                        |
| widget  | location_track_test.dart                |   169 |  5347 |     4 | Dart test file                        |
| widget  | log_tab_test.dart                       |   201 |  6801 |     4 | Dart test file                        |
| widget  | message_input_bar_test.dart             |    60 |  1986 |     7 | Dart test file                        |
| widget  | messages_test.dart                      |  3602 | 109824 |    10 | Chat widget tests                     |
| widget  | peer_info_test.dart                     |   534 | 16075 |     9 | Peer Info widget tests                |
| widget  | public_dht_test.dart                    |   187 |  5292 |     9 | Dart test file                        |
| widget  | settings_dial_peer_test.dart            |   105 |  3379 |     3 | Dart test file                        |
| widget  | settings_direct_invite_test.dart        |   168 |  5419 |     4 | Dart test file                        |
| widget  | settings_network_peers_test.dart        |   135 |  4267 |     3 | Dart test file                        |
| widget  | settings_test.dart                      |   968 | 29639 |     6 | Settings widget tests                 |
| widget  | share_discovery_test.dart               |   241 |  7550 |     4 | Dart test file                        |
| widget  | share_flow_test.dart                    |   165 |  5223 |     9 | Dart test file                        |
| widget  | share_list_test.dart                    |  1445 | 44503 |     9 | Dart test file                        |
| widget  | share_network_test.dart                 |   211 |  6387 |     7 | Dart test file                        |
| widget  | share_publish_test.dart                 |   461 | 13988 |     6 | Dart test file                        |
| widget  | share_upload_test.dart                  |   243 |  7463 |     9 | Dart test file                        |
| test    | widget_test.dart                        |    21 |   624 |     2 | Widget smoke tests                    |

**Total:** 61 test files, 21,768 lines, 680,754 characters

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
