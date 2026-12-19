import uniffi.parchiste.ParchisteException
import uniffi.parchiste.buildBoardSummary
import java.io.File
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    if (args.isEmpty()) {
        System.err.println("Usage: parchiste-cli <config.json>")
        exitProcess(2)
    }
    val json = File(args[0]).readText()
    try {
        print(buildBoardSummary(json))
    } catch (e: ParchisteException) {
        System.err.println(e.message)
        exitProcess(1)
    }
}
