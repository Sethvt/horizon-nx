package dev.alwaysandforever.love;

import java.io.BufferedInputStream;
import java.io.DataInput;
import java.io.DataInputStream;
import java.io.DataOutput;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.GZIPInputStream;

/**
 * Just enough NBT for `servers.dat`: vanilla's uncompressed NBT, every tag kept as read so the
 * entries the launcher doesn't touch (icons, acceptTextures, hidden...) are written back as they
 * were. Strings are Java's modified UTF-8, which DataInput.readUTF/DataOutput.writeUTF speak.
 */
final class Nbt {
    static final byte END = 0, BYTE = 1, SHORT = 2, INT = 3, LONG = 4, FLOAT = 5, DOUBLE = 6,
            BYTE_ARRAY = 7, STRING = 8, LIST = 9, COMPOUND = 10, INT_ARRAY = 11, LONG_ARRAY = 12;

    static final class Tag {
        final byte type;
        Object value;

        Tag(byte type, Object value) {
            this.type = type;
            this.value = value;
        }

        @SuppressWarnings("unchecked")
        Map<String, Tag> compound() {
            return (Map<String, Tag>) value;
        }

        ListTag list() {
            return (ListTag) value;
        }
    }

    static final class ListTag {
        byte elementType;
        final List<Tag> items = new ArrayList<>();
    }

    private Nbt() {
    }

    static Tag compound() {
        return new Tag(COMPOUND, new LinkedHashMap<String, Tag>());
    }

    static Tag string(String s) {
        return new Tag(STRING, s);
    }

    /** The root compound of a file, or an empty one when there is no file. */
    static Tag read(File file) throws IOException {
        if (!file.isFile()) return compound();
        try (InputStream raw = new BufferedInputStream(new FileInputStream(file))) {
            raw.mark(2);
            int a = raw.read(), b = raw.read();
            raw.reset();
            InputStream in = (a == 0x1f && b == 0x8b) ? new GZIPInputStream(raw) : raw;
            DataInputStream data = new DataInputStream(in);
            byte type = data.readByte();
            if (type != COMPOUND) throw new IOException(file.getName() + " isn't NBT");
            data.readUTF();
            return new Tag(COMPOUND, payload(data, COMPOUND, 0));
        }
    }

    static void write(File file, Tag root) throws IOException {
        File part = new File(file.getParentFile(), file.getName() + ".part");
        file.getParentFile().mkdirs();
        try (DataOutputStream out = new DataOutputStream(new FileOutputStream(part))) {
            out.writeByte(COMPOUND);
            out.writeUTF("");
            writePayload(out, root);
        }
        if (file.exists() && !file.delete()) throw new IOException("couldn't replace " + file.getName());
        if (!part.renameTo(file)) throw new IOException("couldn't write " + file.getName());
    }

    private static Object payload(DataInput in, byte type, int depth) throws IOException {
        if (depth > 64) throw new IOException("NBT nested too deep");
        switch (type) {
            case BYTE: return in.readByte();
            case SHORT: return in.readShort();
            case INT: return in.readInt();
            case LONG: return in.readLong();
            case FLOAT: return in.readFloat();
            case DOUBLE: return in.readDouble();
            case BYTE_ARRAY: {
                byte[] b = new byte[checked(in.readInt())];
                in.readFully(b);
                return b;
            }
            case STRING: return in.readUTF();
            case LIST: {
                ListTag list = new ListTag();
                list.elementType = in.readByte();
                int n = checked(in.readInt());
                for (int i = 0; i < n; i++) {
                    list.items.add(new Tag(list.elementType, payload(in, list.elementType, depth + 1)));
                }
                return list;
            }
            case COMPOUND: {
                Map<String, Tag> map = new LinkedHashMap<>();
                while (true) {
                    byte t = in.readByte();
                    if (t == END) break;
                    String name = in.readUTF();
                    map.put(name, new Tag(t, payload(in, t, depth + 1)));
                }
                return map;
            }
            case INT_ARRAY: {
                int[] a = new int[checked(in.readInt())];
                for (int i = 0; i < a.length; i++) a[i] = in.readInt();
                return a;
            }
            case LONG_ARRAY: {
                long[] a = new long[checked(in.readInt())];
                for (int i = 0; i < a.length; i++) a[i] = in.readLong();
                return a;
            }
            default:
                throw new IOException("unknown NBT tag " + type);
        }
    }

    private static int checked(int n) throws IOException {
        if (n < 0 || n > 16 * 1024 * 1024) throw new IOException("NBT array too large");
        return n;
    }

    private static void writePayload(DataOutput out, Tag tag) throws IOException {
        switch (tag.type) {
            case BYTE: out.writeByte((Byte) tag.value); break;
            case SHORT: out.writeShort((Short) tag.value); break;
            case INT: out.writeInt((Integer) tag.value); break;
            case LONG: out.writeLong((Long) tag.value); break;
            case FLOAT: out.writeFloat((Float) tag.value); break;
            case DOUBLE: out.writeDouble((Double) tag.value); break;
            case BYTE_ARRAY: {
                byte[] b = (byte[]) tag.value;
                out.writeInt(b.length);
                out.write(b);
                break;
            }
            case STRING: out.writeUTF((String) tag.value); break;
            case LIST: {
                ListTag list = tag.list();
                out.writeByte(list.items.isEmpty() && list.elementType == 0 ? END : list.elementType);
                out.writeInt(list.items.size());
                for (Tag t : list.items) writePayload(out, t);
                break;
            }
            case COMPOUND: {
                for (Map.Entry<String, Tag> e : tag.compound().entrySet()) {
                    out.writeByte(e.getValue().type);
                    out.writeUTF(e.getKey());
                    writePayload(out, e.getValue());
                }
                out.writeByte(END);
                break;
            }
            case INT_ARRAY: {
                int[] a = (int[]) tag.value;
                out.writeInt(a.length);
                for (int v : a) out.writeInt(v);
                break;
            }
            case LONG_ARRAY: {
                long[] a = (long[]) tag.value;
                out.writeInt(a.length);
                for (long v : a) out.writeLong(v);
                break;
            }
            default:
                throw new IOException("unknown NBT tag " + tag.type);
        }
    }
}
