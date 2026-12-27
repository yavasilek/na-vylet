package com.yavasilek.navylet;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HexFormat;

final class SessionGuardTest {
    private static void check(boolean expected, boolean actual) {
        if (actual != expected) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        check(true, SessionGuard.matches(10, "123", 10, "123"));
        check(false, SessionGuard.matches(-1, "123", -1, "123"));
        check(false, SessionGuard.matches(9, "123", 10, "123"));
        check(false, SessionGuard.matches(10, null, 10, "123"));
        check(false, SessionGuard.matches(10, "124", 10, "123"));
        check(false, SessionGuard.matches(10, "", 10, ""));
        check(true, SessionGuard.installed(2, 2, 1));
        check(false, SessionGuard.installed(1, 2, 1));
        check(false, SessionGuard.installed(3, 2, 1));
        check(false, SessionGuard.installed(2, 2, -1));
        check(false, SessionGuard.installed(2, 2, 2));
        byte[] bytes = new byte[65536 * 3 + 197];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte)i;
        var expected = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
        for (int difference : new int[] {-1, 0, 1}) {
            var output = new ByteArrayOutputStream();
            check(difference == 0, SessionGuard.copy(new ByteArrayInputStream(bytes), output,
                    bytes.length + difference, expected));
            if (difference == 0) check(true, Arrays.equals(bytes, output.toByteArray()));
        }
        bytes[65535] ^= 1;
        check(false, SessionGuard.copy(new ByteArrayInputStream(bytes), new ByteArrayOutputStream(),
                bytes.length, expected));
        System.out.println("Session guards OK: callback IDs, restart, version, length and SHA-256");
    }
}
