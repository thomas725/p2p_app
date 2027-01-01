// Conditional selection of the platform image widget: `dart:io` (native,
// filesystem paths) vs web (URLs). Same pattern as the location/call-audio
// adapters; the chip only ever asks for one decoded thumbnail.

export 'thumbnail_image_io.dart'
    if (dart.library.js_interop) 'thumbnail_image_web.dart';
