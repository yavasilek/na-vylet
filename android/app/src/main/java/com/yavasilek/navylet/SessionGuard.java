package com.yavasilek.navylet;

import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;

/** Extra checks at the Android session boundary, after Rust's preflight. */
final class SessionGuard {
    static final String INVALID = "!Не удалось проверить обновление. Текущая игра сохранена";

    static boolean matches(int id, String op, int active, String expected) {
        return id >= 0 && id == active && op != null && !op.isEmpty() && op.equals(expected);
    }

    static boolean installed(long current, long expected, long original) {
        return current == expected && expected > original && original > 0;
    }

    static String hex(byte[] bytes) {
        String chars = "0123456789abcdef";
        StringBuilder result = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) result.append(chars.charAt((b >> 4) & 15)).append(chars.charAt(b & 15));
        return result.toString();
    }

    static boolean copy(InputStream input, OutputStream target, long length, String expected) throws Exception {
        if (length <= 0) return false;
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        byte[] bytes = new byte[65536];
        long copied = 0;
        int count;
        while ((count = input.read(bytes)) != -1) {
            copied += count;
            if (copied > length) return false;
            sha.update(bytes, 0, count);
            target.write(bytes, 0, count);
        }
        return copied == length && hex(sha.digest()).equals(expected);
    }
}
