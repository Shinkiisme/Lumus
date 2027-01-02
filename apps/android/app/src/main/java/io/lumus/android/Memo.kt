package io.lumus.android

/** Keeps the [max] most recently used results of [load]. */
internal class Memo<K, V>(private val max: Int, private val load: (K) -> V) {
    private val kept = object : LinkedHashMap<K, V>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>) = size > max
    }

    @Synchronized operator fun get(key: K): V = kept.getOrPut(key) { load(key) }
}
