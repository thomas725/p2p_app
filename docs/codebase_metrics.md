# Codebase Metrics

## Summary

| Metric                |                 Value |
|:----------------------|:----------------------|
| Total Rust Files      |                   114 |
| Total Rust Lines      |                50,424 |
| Total Rust Chars      |             1,927,840 |
| Avg Lines/Rust File   |                   442 |
| Avg Chars/Rust File   |                16,910 |
| Covered Rust Lines    | 11,896 / 18,536 (64%) |
| Total Dart Files      |                    68 |
| Total Dart Lines      |                30,897 |
| Total Dart Chars      |               989,771 |
| Avg Lines/Dart File   |                   454 |
| Avg Chars/Dart File   |                14,555 |
| Covered Dart Lines    |  4,873 / 10,354 (47%) |
| Total Kotlin Files    |                     5 |
| Total Kotlin Lines    |                 1,066 |
| Total Kotlin Chars    |                39,756 |
| Avg Lines/Kotlin File |                   213 |
| Avg Chars/Kotlin File |                 7,951 |

**Grand Total:** 187 files, 82,387 lines, 2,957,367 characters

## Rust Source Files

| Folder                  | File                   | Depth | Chars | Lines | Testable | Covered | Purpose                                            |
|:------------------------|:-----------------------|------:|------:|------:|---------:|--------:|---------------------------------------------------:|
| /                       | build.rs               |     5 |  4068 |   117 |        0 |       - | Build script                                       |
| src                     | behavior.rs            |     6 | 36256 |   895 |      111 |  97.30% | Network behavior definitions                       |
| src                     | blocklist.rs           |     2 |  4185 |   110 |       37 |  97.30% | Source file                                        |
| src                     | call_media.rs          |     3 |  8134 |   227 |       63 | 100.00% | Source file                                        |
| src                     | calls.rs               |     3 |  3262 |    90 |       16 | 100.00% | Call session state machine (signaling)             |
| src                     | clipboard.rs           |     3 |  3617 |    98 |        7 | 100.00% | Source file                                        |
| src                     | connected.rs           |     3 |  4305 |   125 |       29 | 100.00% | Connected peers tracking & monitoring              |
| src                     | contacts.rs            |     4 | 14254 |   399 |      118 |  98.31% | Canonical contacts-roster model                    |
| src                     | db.rs                  |     5 | 30253 |   759 |      133 |  88.72% | Database connection & identity mgmt                |
| src                     | db_encryption.rs       |     4 | 22609 |   663 |      141 |  72.34% | Source file                                        |
| src                     | direct_invite.rs       |     4 | 15732 |   419 |      131 |  77.10% | Source file                                        |
| src                     | dm_outbox.rs           |     3 |  5265 |   142 |       54 | 100.00% | Source file                                        |
| src                     | e2e.rs                 |     4 | 16740 |   410 |      120 |  94.17% | Source file                                        |
| src                     | file_transfer.rs       |     5 | 20140 |   507 |      204 |  77.45% | Source file                                        |
| src                     | files.rs               |     6 | 31264 |   813 |      293 |  94.20% | Content-addressed attachment store                 |
| src                     | fmt.rs                 |     4 |  7423 |   222 |       79 |  96.20% | Formatting & display utilities                     |
| src                     | frb_generated.rs       |     6 | 306616 |  7374 |     3470 |   0.00% | flutter_rust_bridge codegen                        |
| src                     | friend_request.rs      |     6 | 25580 |   704 |      285 |  77.89% | Source file                                        |
| src                     | groups.rs              |     3 | 24300 |   650 |      224 |  96.88% | Group management & persistence                     |
| src                     | identity.rs            |     4 | 32890 |   863 |      307 |  94.79% | Users, account keys & device bindings              |
| src                     | lib.rs                 |     1 |  7725 |   210 |        1 | 100.00% | Module declarations & re-exports                   |
| src                     | location.rs            |     5 | 31067 |   842 |      270 |  90.00% | Source file                                        |
| src                     | logging.rs             |     5 | 15092 |   448 |      132 |  91.67% | Logging utilities & setup                          |
| src                     | messages.rs            |     5 | 24963 |   630 |      215 |  99.07% | Message persistence & retrieval                    |
| src                     | mobile_api.rs          |     4 | 18766 |   503 |       75 |  90.67% | Mobile FRB API surface                             |
| src                     | mobile_node.rs         |     5 | 50655 |  1260 |      295 |  50.51% | Mobile node lifecycle & swarm                      |
| src                     | net_diag.rs            |     4 | 22750 |   632 |      220 |  98.64% | Source file                                        |
| src                     | network.rs             |     3 |  2655 |    84 |       18 | 100.00% | Network size classification                        |
| src                     | network_config.rs      |     3 |  7751 |   216 |       68 |  98.53% | Source file                                        |
| src                     | nickname.rs            |     5 | 15875 |   418 |      144 |  98.61% | Nickname management                                |
| src                     | notifications.rs       |     3 | 10739 |   300 |       56 |  98.21% | Source file                                        |
| src                     | peer_lookup.rs         |     5 |  3246 |    88 |       33 |  93.94% | Source file                                        |
| src                     | peers.rs               |     4 | 10590 |   294 |      101 | 100.00% | Peer management & tracking                         |
| src                     | reactions.rs           |     5 | 17802 |   474 |      120 |  95.83% | Source file                                        |
| src                     | relay.rs               |     5 |  3764 |    95 |       27 |  96.30% | Source file                                        |
| src                     | reply.rs               |     4 |  7747 |   206 |       57 | 100.00% | Source file                                        |
| src                     | settings.rs            |     4 | 14515 |   376 |      107 |  98.13% | Source file                                        |
| src                     | shares.rs              |     6 | 47596 |  1265 |      438 |  95.43% | File shares & folder sync (ACLs, manifests, apply) |
| src                     | shares_json.rs         |     4 |  6475 |   195 |       32 | 100.00% | Source file                                        |
| src                     | sort.rs                |     3 |  2787 |    74 |       15 | 100.00% | Source file                                        |
| src                     | swarm_handler.rs       |     6 | 59332 |  1593 |      596 |  41.61% | Network event translation                          |
| src                     | theme.rs               |     4 |  7021 |   231 |       46 |  89.13% | Source file                                        |
| src                     | transcript.rs          |     3 |  2589 |    71 |       10 | 100.00% | Source file                                        |
| src                     | tui_helpers.rs         |     5 | 16596 |   509 |      180 |  97.78% | TUI helper functions & utilities                   |
| src                     | tui_render_state.rs    |     4 | 32394 |   834 |      266 |  97.74% | TUI render state & tab content                     |
| src                     | tui_tabs.rs            |     6 | 12036 |   346 |      132 | 100.00% | Tab management & navigation                        |
| src                     | types.rs               |     4 | 26266 |   672 |       46 |  56.52% | Event & command type defs                          |
| src/api                 | mod.rs                 |     3 | 49830 |  1380 |      334 |  45.81% | FRB API surface                                    |
| src/bin                 | p2p_chat.rs            |     7 |  8639 |   243 |       63 |  25.40% | CLI chat application                               |
| src/bin                 | p2p_chat_server.rs     |     4 |  5335 |   150 |       48 |  20.83% | Headless node + web server entry point             |
| src/bin                 | p2p_chat_tui.rs        |     6 | 14441 |   402 |       80 |  18.75% | Main TUI application entry point                   |
| src/bin/tui             | call_actions.rs        |     4 |  8221 |   233 |      104 |  83.65% | Source file                                        |
| src/bin/tui             | call_audio.rs          |     6 | 19279 |   540 |      178 |  33.15% | Source file                                        |
| src/bin/tui             | click_handlers.rs      |     5 | 26671 |   649 |      325 |  84.31% | Click handlers & index mapping                     |
| src/bin/tui             | command_events.rs      |     5 | 21366 |   542 |      258 |  75.97% | Source file                                        |
| src/bin/tui             | command_processor.rs   |     6 |  2957 |    82 |       26 |  92.31% | Event routing & state updates                      |
| src/bin/tui             | contact_actions.rs     |     6 |  8259 |   220 |       83 |  81.93% | Source file                                        |
| src/bin/tui             | contacts.rs            |     8 | 12986 |   309 |      136 | 100.00% | Canonical contacts-roster model                    |
| src/bin/tui             | early_out.rs           |     3 |  6226 |   155 |       88 |  87.50% | Source file                                        |
| src/bin/tui             | editing.rs             |     6 |  6325 |   149 |       81 |  75.31% | Source file                                        |
| src/bin/tui             | event_appliers.rs      |     4 | 15755 |   451 |      197 |  95.94% | Source file                                        |
| src/bin/tui             | event_source.rs        |     4 |  1227 |    40 |       12 |  41.67% | Terminal event polling (60 FPS)                    |
| src/bin/tui             | group_actions.rs       |     5 |  2759 |    66 |       30 | 100.00% | Source file                                        |
| src/bin/tui             | groups.rs              |     4 |  2378 |    56 |       31 |  87.10% | Group management & persistence                     |
| src/bin/tui             | init.rs                |     4 |  4274 |   124 |       41 |  70.73% | Source file                                        |
| src/bin/tui             | input_processor.rs     |     7 | 20467 |   513 |      214 |  92.06% | Input event routing & processing                   |
| src/bin/tui             | key_probe.rs           |     5 |  6907 |   197 |       77 |  62.34% | Keyboard enhancement probe                         |
| src/bin/tui             | location_export.rs     |     5 | 20918 |   557 |       90 |  88.89% | Source file                                        |
| src/bin/tui             | main_loop.rs           |     6 | 15989 |   400 |      163 |  22.70% | Task orchestration & async                         |
| src/bin/tui             | message_actions.rs     |     5 | 11292 |   280 |      120 |  75.83% | Source file                                        |
| src/bin/tui             | message_handlers.rs    |     5 | 20537 |   627 |      301 |  92.03% | Message sending logic                              |
| src/bin/tui             | messages.rs            |     4 |  2712 |    76 |       30 |  90.00% | Message persistence & retrieval                    |
| src/bin/tui             | navigation_actions.rs  |     5 | 12615 |   307 |      103 |  96.12% | Source file                                        |
| src/bin/tui             | nickname_actions.rs    |     5 |  9210 |   240 |      122 |  86.89% | Source file                                        |
| src/bin/tui             | peer_lookup_actions.rs |     3 |  5076 |   136 |       57 |  78.95% | Source file                                        |
| src/bin/tui             | peer_trust_actions.rs  |     5 |  6806 |   173 |       78 |  82.05% | Source file                                        |
| src/bin/tui             | prompt_actions.rs      |     5 |  7712 |   219 |       81 | 100.00% | Source file                                        |
| src/bin/tui             | prompts.rs             |     4 | 18144 |   469 |      194 |  89.69% | Source file                                        |
| src/bin/tui             | scroll_handlers.rs     |     4 | 23166 |   625 |      268 |  91.42% | Scroll & hover-aware navigation                    |
| src/bin/tui             | settings_actions.rs    |     4 |  8272 |   195 |       92 |  34.78% | Source file                                        |
| src/bin/tui             | share_actions.rs       |     5 | 32387 |   885 |      405 |  85.68% | Source file                                        |
| src/bin/tui             | shares.rs              |     4 | 18076 |   432 |      195 |  96.92% | File shares & folder sync (ACLs, manifests, apply) |
| src/bin/tui             | state.rs               |     2 | 26913 |   559 |        7 | 100.00% | Shared application state                           |
| src/bin/tui             | tabs.rs                |     3 |  2543 |    66 |       37 | 100.00% | Source file                                        |
| src/bin/tui             | transcript.rs          |     7 | 22747 |   563 |      259 |  87.64% | Source file                                        |
| src/bin/tui             | typing.rs              |     4 |  1994 |    57 |       27 | 100.00% | Source file                                        |
| src/bin/tui/render_loop | layout.rs              |     5 |  5260 |   132 |       73 |  82.19% | UI layout component rendering                      |
| src/bin/tui/render_loop | mod.rs                 |     6 | 18709 |   467 |      204 |  82.35% | Render loop orchestration (60 FPS)                 |
| src/generated           | columns.rs             |     1 |  4561 |   108 |        0 |       - | Auto-generated column definitions                  |
| src/generated           | mod.rs                 |     0 |   488 |    11 |        0 |       - | Module declarations                                |
| src/generated           | models_insertable.rs   |     1 | 11215 |   317 |        0 |       - | Insertable data models                             |
| src/generated           | models_queryable.rs    |     1 | 14539 |   397 |        0 |       - | Queryable data models                              |
| src/generated           | schema.rs              |     2 |  9786 |   330 |      161 |  93.17% | Database schema (Diesel)                           |
| src/mobile_node         | chat.rs                |     5 |  5353 |   160 |       47 |  95.74% | Source file                                        |
| src/mobile_node         | event_json.rs          |     4 | 13260 |   366 |      127 |  92.91% | Source file                                        |
| src/mobile_node         | groups.rs              |     4 |  7752 |   195 |       55 |  70.91% | Group management & persistence                     |
| src/shares              | apply.rs               |     4 |  7183 |   201 |       66 |  93.94% | Source file                                        |
| src/shares              | local_files.rs         |     7 | 15743 |   376 |      172 |  90.12% | Source file                                        |
| src/shares              | owners.rs              |     3 |  5677 |   143 |       41 | 100.00% | Source file                                        |
| src/swarm_handler       | dm.rs                  |     5 | 16419 |   393 |      151 |  79.47% | Source file                                        |
| src/swarm_handler       | groups.rs              |     6 | 15297 |   367 |      139 |  13.67% | Group management & persistence                     |
| src/swarm_handler       | shares.rs              |     7 | 13241 |   371 |      160 |  77.50% | File shares & folder sync (ACLs, manifests, apply) |
| src/swarm_handler       | signaling.rs           |     6 | 13421 |   354 |      117 |  37.61% | Source file                                        |
| src/tui_render          | chat.rs                |     4 |  7347 |   206 |      100 |  98.00% | TUI chat & DM pane renderer                        |
| src/tui_render          | groups.rs              |     5 |  5197 |   139 |       73 |  94.52% | TUI groups renderer                                |
| src/tui_render          | mod.rs                 |     4 | 16674 |   376 |      157 |  82.80% | TUI render chrome & dispatch                       |
| src/tui_render          | peer_info.rs           |     3 |  2792 |    76 |       37 | 100.00% | TUI peer-info renderer                             |
| src/tui_render          | peers.rs               |     5 |  5890 |   136 |       63 | 100.00% | TUI peers-table renderer                           |
| src/tui_render          | settings.rs            |     5 | 21496 |   614 |      269 |  97.03% | TUI settings renderer                              |
| src/tui_render          | shares.rs              |     4 |  8589 |   230 |      119 | 100.00% | TUI shares renderer                                |
| src/web                 | location.rs            |     4 |  3137 |    85 |       49 |  83.67% | Source file                                        |
| src/web                 | methods.rs             |     5 | 36062 |   961 |      375 |  70.40% | Web JSON method dispatch                           |
| src/web                 | mod.rs                 |     7 | 20645 |   521 |      184 |  79.35% | Web server (axum HTTP+WS)                          |
| src/web                 | params.rs              |     3 | 15009 |   572 |       14 | 100.00% | Source file                                        |

**Total:** 114 files, 50,424 lines, 1,927,840 characters (11896/18536 testable lines covered, 64%)

## Rust Test Files

| Folder | File                               | Lines | Chars | Depth | Description                           |
|:-------|:-----------------------------------|------:|------:|------:|--------------------------------------:|
| shared | logging_test_utils.rs              |    18 |   877 |     2 | Logging test helpers                  |
| shared | tui_test_state.rs                  |   250 |  7360 |     6 | TUI test state builders               |
| tests  | additional_coverage.rs             |   149 |  4558 |     2 | Additional coverage tests             |
| tests  | behavior.rs                        |   252 |  7228 |     5 | behavior module tests                 |
| tests  | db.rs                              |   263 |  8079 |     4 | database module tests                 |
| tests  | db_selection.rs                    |    73 |  2253 |     3 | Database selection tests              |
| tests  | fmt.rs                             |   360 | 10092 |     2 | fmt module tests                      |
| tests  | location_integration.rs            |   379 | 13038 |     4 | Test file                             |
| tests  | logging.rs                         |   335 |  9679 |     3 | logging module tests                  |
| tests  | messages.rs                        |   572 | 18456 |     5 | messages module tests                 |
| tests  | network.rs                         |    49 |  1638 |     1 | network module tests                  |
| tests  | nickname.rs                        |   448 | 14657 |     5 | nickname module tests                 |
| tests  | p2p_integration.rs                 |  1099 | 39671 |    10 | P2P integration tests                 |
| tests  | peers.rs                           |   317 |  9240 |     4 | peers module tests                    |
| tests  | swarm_handler.rs                   |  1292 | 44700 |     8 | swarm_handler module tests            |
| tests  | test_utils.rs                      |    53 |  1864 |     2 | Test utilities                        |
| tests  | tui_binary_integration.rs          |   333 | 10403 |     3 | TUI binary integration tests          |
| tests  | tui_chat.rs                        |   741 | 23664 |     4 | TUI chat functionality tests          |
| tests  | tui_helpers.rs                     |   437 | 13396 |     3 | TUI helpers tests                     |
| tests  | tui_integration.rs                 |   711 | 24380 |     4 | TUI integration tests                 |
| tests  | tui_render_integration.rs          |  2406 | 85946 |     6 | TUI render integration tests          |
| tests  | tui_state.rs                       |   269 |  8303 |     2 | TUI state tests                       |
| tests  | tui_tasks.rs                       |   245 |  7811 |     7 | TUI task tests                        |
| tests  | types.rs                           |   336 |  9948 |     2 | types module tests                    |
| unit   | unit_api.rs                        |   269 |  8562 |     4 | Test file                             |
| unit   | unit_behavior.rs                   |   162 |  5516 |     3 | Unit tests for behavior module        |
| unit   | unit_bin_p2p_chat_server.rs        |   129 |  3843 |     2 | Test file                             |
| unit   | unit_bin_tui_click_handlers.rs     |  1105 | 40694 |     4 | Unit tests for TUI click handlers     |
| unit   | unit_bin_tui_command_processor.rs  |  2351 | 80442 |     5 | Unit tests for TUI command processor  |
| unit   | unit_bin_tui_event_source.rs       |    44 |  1352 |     2 | Unit tests for TUI event source       |
| unit   | unit_bin_tui_input_processor.rs    |  8495 | 303253 |     6 | Unit tests for TUI input processor    |
| unit   | unit_bin_tui_key_probe.rs          |   138 |  4886 |     3 | Test file                             |
| unit   | unit_bin_tui_main_loop.rs          |   233 |  7016 |     3 | Unit tests for TUI main loop          |
| unit   | unit_bin_tui_message_handlers.rs   |   600 | 19637 |     5 | Unit tests for TUI message handlers   |
| unit   | unit_bin_tui_render_loop_layout.rs |   179 |  6343 |     2 | Test file                             |
| unit   | unit_bin_tui_render_loop_mod.rs    |   594 | 21126 |     4 | Unit tests for TUI render loop        |
| unit   | unit_bin_tui_scroll_handlers.rs    |   981 | 32111 |     4 | Unit tests for TUI scroll handlers    |
| unit   | unit_bin_tui_state.rs              |  1989 | 67253 |     3 | Unit tests for TUI state              |
| unit   | unit_bin_tui_test_helpers.rs       |   240 |  8615 |     5 | Unit tests for TUI test helpers       |
| unit   | unit_blocklist.rs                  |   112 |  3932 |     3 | Test file                             |
| unit   | unit_call_media.rs                 |   147 |  4701 |     3 | Test file                             |
| unit   | unit_calls.rs                      |    90 |  2955 |     1 | calls module tests                    |
| unit   | unit_connected.rs                  |   160 |  5112 |     3 | Unit tests for connected module       |
| unit   | unit_contacts.rs                   |   444 | 15109 |     4 | contacts module tests                 |
| unit   | unit_db.rs                         |   312 | 10040 |     3 | Unit tests for database module        |
| unit   | unit_direct_invite.rs              |   222 |  7365 |     3 | Test file                             |
| unit   | unit_dm_outbox.rs                  |   171 |  5813 |     4 | Test file                             |
| unit   | unit_e2e.rs                        |   353 | 13250 |     3 | Test file                             |
| unit   | unit_file_transfer.rs              |   276 |  9628 |     4 | Test file                             |
| unit   | unit_files.rs                      |   603 | 22666 |     4 | files module tests                    |
| unit   | unit_friend_request.rs             |   571 | 20603 |     4 | Test file                             |
| unit   | unit_groups.rs                     |   649 | 23459 |     5 | Unit tests for groups module          |
| unit   | unit_identity.rs                   |   747 | 29217 |     4 | identity module tests                 |
| unit   | unit_lib.rs                        |   298 |  8790 |     3 | Unit tests for library re-exports/api |
| unit   | unit_location.rs                   |   487 | 16923 |     3 | Test file                             |
| unit   | unit_logging.rs                    |   224 |  5685 |     4 | Unit tests for logging module         |
| unit   | unit_messages.rs                   |   685 | 25897 |     4 | Unit tests for messages module        |
| unit   | unit_mobile_api.rs                 |   512 | 16022 |     3 | Test file                             |
| unit   | unit_mobile_node.rs                |  1286 | 41219 |     4 | Test file                             |
| unit   | unit_net_diag.rs                   |   509 | 16720 |     3 | Test file                             |
| unit   | unit_network.rs                    |    51 |  1650 |     2 | Unit tests for network module         |
| unit   | unit_network_config.rs             |   167 |  5564 |     4 | Test file                             |
| unit   | unit_nickname.rs                   |   297 | 10762 |     4 | Unit tests for nickname module        |
| unit   | unit_peer_lookup.rs                |    85 |  2710 |     5 | Test file                             |
| unit   | unit_peers.rs                      |   113 |  3428 |     3 | Unit tests for peers module           |
| unit   | unit_relay.rs                      |    51 |  1450 |     2 | Test file                             |
| unit   | unit_reply.rs                      |   230 |  8222 |     3 | Test file                             |
| unit   | unit_settings.rs                   |   279 |  8759 |     4 | Test file                             |
| unit   | unit_shares.rs                     |  2028 | 73794 |     6 | shares module tests                   |
| unit   | unit_sort.rs                       |   123 |  2770 |     3 | Test file                             |
| unit   | unit_swarm_handler.rs              |   580 | 19352 |     4 | Unit tests for swarm_handler module   |
| unit   | unit_transcript.rs                 |   120 |  3371 |     3 | Test file                             |
| unit   | unit_tui_helpers.rs                |   437 | 14146 |     5 | Unit tests for TUI helpers            |
| unit   | unit_tui_render_state.rs           |   416 | 13159 |     2 | Unit tests for TUI render state       |
| unit   | unit_tui_tabs.rs                   |   333 | 10827 |     3 | Unit tests for TUI tabs               |
| unit   | unit_tui_test_state.rs             |    99 |  3105 |     2 | Unit tests for TUI test state         |
| unit   | unit_types.rs                      |   516 | 16643 |     4 | Unit tests for types module           |
| unit   | unit_web_mod.rs                    |  1467 | 51233 |     9 | Test file                             |

**Total:** 78 test files, 45,146 lines, 1,543,941 characters

## Dart Source Files

| Folder       | File                             | Depth | Chars | Lines | Testable | Covered | Purpose                          |
|:-------------|:---------------------------------|------:|------:|------:|---------:|--------:|---------------------------------:|
| lib          | main.dart                        |     5 |  3163 |   108 |       40 |  50.00% | Flutter app entry point          |
| lib          | chat_message_ext.dart            |     3 |  2342 |    60 |       25 | 100.00% | Hand-written message helpers     |
| lib          | frb_node_api.dart                |     5 | 22951 |   791 |      252 |   5.16% | In-process FRB transport         |
| lib          | http_node_api.dart               |     8 | 48629 |  1535 |      656 |  46.65% | WebSocket/HTTP transport         |
| lib          | location_json.dart               |     5 |  2270 |    59 |       37 |   0.00% | Dart source file                 |
| lib          | node_api.dart                    |     4 | 22532 |   628 |        1 | 100.00% | Transport-agnostic node API      |
| lib          | node_transport.dart              |     4 |  3390 |   105 |       27 |   0.00% | Duplex transport abstraction     |
| lib          | shares_json.dart                 |     5 |  3471 |    95 |       59 |  81.36% | Dart source file                 |
| lib/src/rust | api.dart                         |     5 | 45962 |  1281 |      275 |   9.45% | FRB API bindings (generated)     |
| lib/src/rust | connected.dart                   |     5 |  1431 |    43 |        9 |   0.00% | Dart source file                 |
| lib/src/rust | direct_invite.dart               |     5 |  2420 |    83 |       24 |   8.33% | Dart source file                 |
| lib/src/rust | frb_generated.dart               |     6 | 240593 |  7697 |     3133 |   0.06% | flutter_rust_bridge codegen      |
| lib/src/rust | frb_generated.io.dart            |     3 | 32338 |  1347 |        5 |   0.00% | FRB IO bindings (generated)      |
| lib/src/rust | frb_generated.web.dart           |     2 | 32258 |  1347 |        - |       - | FRB web bindings (generated)     |
| lib/src/rust | location.dart                    |     5 |  6216 |   198 |       60 |   1.67% | Dart source file                 |
| lib/src/rust | mobile_api.dart                  |     5 | 15852 |   486 |      136 |   5.88% | Mobile API bindings (generated)  |
| lib/src/rust | mobile_node.dart                 |     5 | 17139 |   538 |      166 |   4.22% | Mobile node bindings (generated) |
| lib/src/rust | net_diag.dart                    |     5 |  7968 |   256 |       81 |   2.47% | Dart source file                 |
| lib/src/rust | network_config.dart              |     5 |  1182 |    43 |       10 |  10.00% | Dart source file                 |
| lib/src/rust | notifications.dart               |     5 |  2232 |    76 |       23 |   8.70% | Dart source file                 |
| lib/src/rust | reactions.dart                   |     5 |  1113 |    37 |        9 |  11.11% | Dart source file                 |
| lib/src/rust | reply.dart                       |     5 |  1697 |    47 |        9 |  77.78% | Dart source file                 |
| lib/src/rust | settings.dart                    |     5 |  1838 |    56 |       15 |   6.67% | Settings screen                  |
| lib/src/rust | shares.dart                      |     5 |  4405 |   159 |       42 |  45.24% | Dart source file                 |
| lib/src/rust | theme.dart                       |     5 |  1851 |    68 |       21 |   9.52% | Dart source file                 |
| lib          | call_screen.dart                 |     9 | 16568 |   513 |      186 |  91.94% | Call overlay screen              |
| lib          | contact_list.dart                |    10 | 19677 |   602 |      245 |  98.78% | Contacts roster screen           |
| lib          | dm_chat.dart                     |     7 | 30179 |   848 |      392 |  70.92% | Direct-message chat screen       |
| lib          | group_chat.dart                  |     8 | 15709 |   453 |      218 |  74.31% | Group chat screen                |
| lib          | group_list.dart                  |     9 |  7448 |   247 |      108 |  98.15% | Group list screen                |
| lib          | home.dart                        |    11 | 67936 |  1895 |      834 |  61.51% | App shell & broadcast chat       |
| lib          | location_share.dart              |    10 | 13598 |   422 |      185 |  79.46% | Dart source file                 |
| lib          | location_track.dart              |    13 |  7613 |   248 |      104 |  98.08% | Dart source file                 |
| lib          | log_tab.dart                     |    10 |  3493 |   123 |       51 |  43.14% | Log tab screen                   |
| lib          | messages.dart                    |    13 | 49319 |  1509 |      553 |  94.94% | Shared chat widgets              |
| lib          | nav_bar.dart                     |     3 |  1252 |    34 |        5 | 100.00% | Tab navigation bar               |
| lib          | peer_info.dart                   |     9 | 20265 |   606 |      230 |  92.17% | Peer Info screen                 |
| lib          | settings.dart                    |    13 | 65114 |  2019 |      811 |  87.92% | Settings screen                  |
| lib          | share_detail.dart                |    12 | 35921 |  1097 |      487 |  91.79% | Dart source file                 |
| lib          | share_discovery.dart             |     8 |  6735 |   213 |       84 |  79.76% | Dart source file                 |
| lib          | share_list.dart                  |    12 | 10967 |   327 |      117 |  95.73% | Dart source file                 |
| lib          | share_network.dart               |     8 |  4271 |   137 |       48 | 100.00% | Dart source file                 |
| lib          | share_publish.dart               |     9 |  9528 |   287 |      116 |  98.28% | Dart source file                 |
| lib          | attachments.dart                 |     4 |  3656 |    92 |       25 |  48.00% | File picker & opener seams       |
| lib          | blocklist.dart                   |     2 |   755 |    19 |        6 | 100.00% | Dart source file                 |
| lib          | call_audio.dart                  |     4 |  4139 |   104 |       27 |  96.30% | Dart source file                 |
| lib          | call_audio_device.dart           |     2 |   436 |    11 |        1 | 100.00% | Dart source file                 |
| lib          | call_audio_platform.dart         |     2 |   850 |    26 |        6 | 100.00% | Dart source file                 |
| lib          | call_audio_platform_android.dart |     4 |  3895 |   102 |       40 | 100.00% | Dart source file                 |
| lib          | call_audio_platform_web.dart     |     5 |  7096 |   192 |        - |       - | Dart source file                 |
| lib          | event_bus.dart                   |     2 |  1813 |    45 |        8 |  75.00% | Node event fan-out               |
| lib          | location.dart                    |     3 |  4274 |   117 |       18 |  66.67% | Dart source file                 |
| lib          | location_device.dart             |     2 |   795 |    17 |        1 | 100.00% | Dart source file                 |
| lib          | location_device_io.dart          |     5 |  4064 |   119 |       40 |  85.00% | Dart source file                 |
| lib          | location_device_web.dart         |     6 |  6872 |   208 |        - |       - | Dart source file                 |
| lib          | location_export.dart             |     2 |  1230 |    35 |        5 |  60.00% | Dart source file                 |
| lib          | location_session.dart            |     7 | 12925 |   388 |      143 |  91.61% | Dart source file                 |
| lib          | notifications.dart               |     3 |  5765 |   158 |       36 |  72.22% | Dart source file                 |
| lib          | notifications_platform.dart      |     0 |   931 |    18 |        3 |   0.00% | Dart source file                 |
| lib          | notifications_platform_web.dart  |     3 |  2742 |    65 |        - |       - | Dart source file                 |
| lib          | reply.dart                       |     3 |  2910 |    63 |       21 | 100.00% | Dart source file                 |
| lib          | share_discovery_merge.dart       |     3 |  1301 |    30 |        9 | 100.00% | Dart source file                 |
| lib          | share_folders.dart               |     1 |  1171 |    29 |        8 |  25.00% | Dart source file                 |
| lib          | share_peers.dart                 |     3 |  1893 |    47 |       11 | 100.00% | Dart source file                 |
| lib          | text_prompt_dialog.dart          |     7 |  3365 |   120 |       43 |  93.02% | Dart source file                 |
| lib          | theme.dart                       |     2 |  1833 |    54 |        8 |  12.50% | Dart source file                 |
| lib          | ui_utils.dart                    |     3 |  2430 |    62 |        6 |  83.33% | Shared formatting & env helpers  |
| lib          | web_audio.dart                   |     4 |  1794 |    53 |        - |       - | Dart source file                 |

**Total:** 68 files, 30,897 lines, 989,771 characters (4873/10354 testable lines covered, 47%)

## Dart Test Files

| Folder  | File                             | Lines | Chars | Depth | Description                           |
|:--------|:---------------------------------|------:|------:|------:|--------------------------------------:|
| helpers | fake_node_api.dart               |  1472 | 46330 |     4 | In-memory node fake                   |
| unit    | api_test.dart                    |    32 |   895 |     4 | Dart API layer unit tests             |
| unit    | attachments_test.dart            |   132 |  4053 |     5 | Attachment helper tests               |
| unit    | blocklist_test.dart              |    47 |  1429 |     4 | Dart test file                        |
| unit    | call_audio_android_test.dart     |   167 |  5393 |     5 | Dart test file                        |
| unit    | call_audio_test.dart             |    93 |  3466 |     5 | Dart test file                        |
| unit    | http_node_api_test.dart          |  1085 | 35571 |    10 | Web transport wire-contract tests     |
| unit    | location_session_test.dart       |   488 | 14981 |     6 | Dart test file                        |
| unit    | location_test.dart               |   186 |  6323 |     6 | Dart test file                        |
| unit    | notifications_test.dart          |   120 |  4374 |     3 | Dart test file                        |
| unit    | reply_test.dart                  |    67 |  2304 |     4 | Dart test file                        |
| unit    | ui_utils_test.dart               |    40 |  1442 |     4 | Dart test file                        |
| util    | name_origin_test.dart            |    51 |  1631 |     4 | Dart test file                        |
| util    | reply_test.dart                  |   212 |  5607 |     7 | Dart test file                        |
| widget  | attachment_chip_test.dart        |    91 |  2630 |     7 | Attachment chip widget tests          |
| widget  | call_screen_test.dart            |   737 | 22466 |    12 | Call screen widget tests              |
| widget  | contact_list_test.dart           |   938 | 30854 |     7 | Contacts roster widget tests          |
| widget  | device_binding_test.dart         |    72 |  1990 |     5 | Device-binding prompt tests           |
| widget  | friend_request_test.dart         |   288 |  9088 |     6 | Dart test file                        |
| widget  | group_list_test.dart             |   233 |  7295 |     5 | Group list widget tests               |
| widget  | home_contact_nickname_test.dart  |   101 |  3475 |     5 | Dart test file                        |
| widget  | home_last_connection_test.dart   |   108 |  3735 |     5 | Dart test file                        |
| widget  | home_roster_refresh_test.dart    |   388 | 11052 |     6 | Dart test file                        |
| widget  | home_share_delete_test.dart      |   232 |  7816 |     6 | Dart test file                        |
| widget  | home_share_folder_test.dart      |   227 |  8424 |     7 | Dart test file                        |
| widget  | location_share_test.dart         |   188 |  5999 |     4 | Dart test file                        |
| widget  | location_track_test.dart         |   169 |  5347 |     4 | Dart test file                        |
| widget  | messages_test.dart               |  3135 | 94963 |    10 | Chat widget tests                     |
| widget  | peer_info_test.dart              |   515 | 15469 |     6 | Peer Info widget tests                |
| widget  | public_dht_test.dart             |   192 |  5445 |     7 | Dart test file                        |
| widget  | settings_dial_peer_test.dart     |   105 |  3379 |     3 | Dart test file                        |
| widget  | settings_direct_invite_test.dart |   168 |  5419 |     4 | Dart test file                        |
| widget  | settings_network_peers_test.dart |   135 |  4267 |     3 | Dart test file                        |
| widget  | settings_test.dart               |   752 | 23012 |     6 | Settings widget tests                 |
| widget  | share_discovery_test.dart        |   227 |  7221 |     4 | Dart test file                        |
| widget  | share_flow_test.dart             |   166 |  5262 |     9 | Dart test file                        |
| widget  | share_list_test.dart             |  1415 | 43735 |     9 | Dart test file                        |
| widget  | share_network_test.dart          |   211 |  6387 |     7 | Dart test file                        |
| widget  | share_publish_test.dart          |   433 | 13171 |     6 | Dart test file                        |
| widget  | share_upload_test.dart           |   162 |  4988 |     6 | Dart test file                        |
| test    | widget_test.dart                 |    21 |   624 |     2 | Widget smoke tests                    |

**Total:** 41 test files, 15,601 lines, 487,312 characters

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
