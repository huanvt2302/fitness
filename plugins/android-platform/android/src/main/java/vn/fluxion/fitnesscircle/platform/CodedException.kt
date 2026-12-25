package vn.fluxion.fitnesscircle.platform

/** A failure that Rust can tell apart by its code. The code never holds personal data. */
internal class CodedException(val code: String) : Exception(code)
