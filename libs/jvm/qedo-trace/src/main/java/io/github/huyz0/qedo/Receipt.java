package io.github.huyz0.qedo;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** Tells {@code qedo tests … -- COMMAND} which tests passed. */
final class Receipt {
  private Receipt() {}

  /**
   * Notes a passed test in the file that Qedo names. Without the note, Qedo reports the test as
   * not run, so errors need no word.
   */
  static void passed(String path, TestFile file, String test) {
    if (path == null) {
      return;
    }
    try {
      Files.writeString(Path.of(path), file.id() + "\t" + test + "\n", StandardOpenOption.APPEND);
    } catch (IOException e) {
      // Qedo removes its file at the end.
    }
  }
}
