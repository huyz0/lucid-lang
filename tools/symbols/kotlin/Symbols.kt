import org.jetbrains.kotlin.analysis.api.KaExperimentalApi
import org.jetbrains.kotlin.analysis.api.components.resolveToCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.session.analyze
import org.jetbrains.kotlin.analysis.api.standalone.buildStandaloneAnalysisAPISession
import org.jetbrains.kotlin.analysis.api.symbols.symbol
import org.jetbrains.kotlin.analysis.api.symbols.allOverriddenSymbols
import org.jetbrains.kotlin.analysis.api.types.isBooleanType
import org.jetbrains.kotlin.analysis.api.types.isIntType
import org.jetbrains.kotlin.analysis.project.structure.builder.*
import org.jetbrains.kotlin.platform.jvm.JvmPlatforms
import org.jetbrains.kotlin.psi.*
import java.io.File
import kotlin.io.path.Path
import kotlin.system.exitProcess

@OptIn(KaExperimentalApi::class)
fun main(args: Array<String>) {
    try {
        val (root, classpath, contract, method) = args
        val session = buildStandaloneAnalysisAPISession {
            buildKtModuleProvider {
                val jvm = JvmPlatforms.defaultJvmPlatform
                platform = jvm
                val sdk = buildKtSdkModule {
                    libraryName = "JDK"
                    platform = jvm
                    addBinaryRootsFromJdkHome(Path(System.getProperty("java.home")), isJre = false)
                }
                val libs = buildKtLibraryModule {
                    libraryName = "dependencies"
                    platform = jvm
                    addBinaryRoots(classpath.split(File.pathSeparator).map { Path(it) })
                }
                val sources = buildKtSourceModule {
                    moduleName = "main"
                    platform = jvm
                    addSourceRoot(Path(root))
                    addRegularDependency(sdk)
                    addRegularDependency(libs)
                }
                addModule(sdk)
                addModule(libs)
                addModule(sources)
            }
        }
        for ((module, files) in session.modulesWithFiles) {
            analyze(module) {
                for (file in files.filterIsInstance<KtFile>()) {
                    for (owner in file.declarations.filterIsInstance<KtClassOrObject>()) {
                        for (fn in owner.declarations.filterIsInstance<KtNamedFunction>()) {
                            val line = file.text.take(fn.textOffset).count { it == '\n' } + 1
                            fn.acceptChildren(object : KtTreeVisitorVoid() {
                                override fun visitCallExpression(expression: KtCallExpression) {
                                    super.visitCallExpression(expression)
                                    val call = expression.resolveToCall()?.singleFunctionCallOrNull() ?: return
                                    val target = call.symbol.psi as? KtNamedFunction ?: return
                                    val dest = target.containingKtFile
                                    val position = dest.text.take(target.textOffset).count { it == '\n' } + 1
                                    println("edge\t${file.virtualFilePath}\t$line\t${target.name}\t${dest.virtualFilePath}\t$position")
                                }
                            })
                            for (base in fn.symbol.allOverriddenSymbols) {
                                val decl = base.psi as? KtNamedFunction ?: continue
                                if (decl.hasBody()) continue
                                val src = decl.containingKtFile
                                val start = src.text.take(decl.textOffset).count { it == '\n' } + 1
                                println("edge\t${src.virtualFilePath}\t$start\tdispatch\t${file.virtualFilePath}\t$line")
                            }
                            if (fn.name != method || !fn.hasBody()) continue
                            val symbol = fn.symbol
                            if (!symbol.returnType.isBooleanType || symbol.valueParameters.singleOrNull()?.returnType?.isIntType != true) continue
                            if (symbol.allOverriddenSymbols.none { it.callableId?.classId?.asFqNameString() == contract }) continue
                            println("${owner.name}\t${file.virtualFilePath}\t$line")
                        }
                    }
                }
            }
        }
    } catch (e: Throwable) {
        e.printStackTrace()
        exitProcess(1)
    }
    exitProcess(0)
}
