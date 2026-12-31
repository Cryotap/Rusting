package dev.rusting.p2p;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The DHT's message format. Values are Long, byte[], List or Map with String
 * keys. Input comes from strangers, so anything odd is refused.
 */
public final class Bencode {
    private final byte[] data;
    private int at;

    private Bencode(byte[] data) {
        this.data = data;
    }

    public static byte[] encode(Object value) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        write(value, out);
        return out.toByteArray();
    }

    private static void write(Object value, ByteArrayOutputStream out) {
        if (value instanceof Long || value instanceof Integer) {
            out.writeBytes(("i" + value + "e").getBytes(StandardCharsets.US_ASCII));
        } else if (value instanceof byte[] bytes) {
            out.writeBytes((bytes.length + ":").getBytes(StandardCharsets.US_ASCII));
            out.writeBytes(bytes);
        } else if (value instanceof String text) {
            write(text.getBytes(StandardCharsets.UTF_8), out);
        } else if (value instanceof List<?> list) {
            out.write('l');
            list.forEach(item -> write(item, out));
            out.write('e');
        } else if (value instanceof Map<?, ?> map) {
            out.write('d');
            // keys must be in order
            new TreeMap<Object, Object>(map).forEach((key, item) -> {
                write(key, out);
                write(item, out);
            });
            out.write('e');
        } else {
            throw new IllegalArgumentException("cannot encode " + value);
        }
    }

    /** The value in {@code data}, or null if it is not well formed. */
    public static Object decode(byte[] data) {
        try {
            Bencode in = new Bencode(data);
            Object value = in.read(0);
            return in.at == data.length ? value : null;
        } catch (RuntimeException broken) {
            return null;
        }
    }

    private Object read(int depth) {
        if (depth > 8) {
            throw new IllegalStateException("too deep");
        }
        byte first = data[at];
        if (first == 'i') {
            at++;
            return number('e');
        }
        if (first == 'l') {
            at++;
            List<Object> list = new ArrayList<>();
            while (data[at] != 'e') {
                list.add(read(depth + 1));
            }
            at++;
            return list;
        }
        if (first == 'd') {
            at++;
            Map<String, Object> map = new TreeMap<>();
            while (data[at] != 'e') {
                String key = new String(bytes(), StandardCharsets.UTF_8);
                map.put(key, read(depth + 1));
            }
            at++;
            return map;
        }
        return bytes();
    }

    private byte[] bytes() {
        long length = number(':');
        if (length < 0 || length > data.length - at) {
            throw new IllegalStateException("bad length");
        }
        byte[] out = java.util.Arrays.copyOfRange(data, at, at + (int) length);
        at += (int) length;
        return out;
    }

    private long number(char end) {
        int from = at;
        while (data[at] != end) {
            at++;
        }
        long value = Long.parseLong(new String(data, from, at - from, StandardCharsets.US_ASCII));
        at++;
        return value;
    }
}
