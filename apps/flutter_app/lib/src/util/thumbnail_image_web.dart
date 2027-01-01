// Web thumbnail rendering: the location is always a download URL.
import 'package:flutter/material.dart';

Widget thumbnailImage(String location, {required bool remote}) => Image.network(
  location,
  height: 120,
  fit: BoxFit.cover,
  errorBuilder: (_, __, ___) => const SizedBox.shrink(),
);
