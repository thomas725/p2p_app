// Native thumbnail rendering: filesystem path for the in-process transport,
// URL for the remote (HTTP) one.
import 'dart:io';

import 'package:flutter/material.dart';

Widget thumbnailImage(String location, {required bool remote}) => remote
    ? Image.network(
        location,
        height: 120,
        fit: BoxFit.cover,
        errorBuilder: (_, __, ___) => const SizedBox.shrink(),
      )
    : Image.file(
        File(location),
        height: 120,
        fit: BoxFit.cover,
        errorBuilder: (_, __, ___) => const SizedBox.shrink(),
      );
