import java.util.Properties
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

android {
    compileSdk = 37
    // Gradle removes the symbols from the native library of a release only when it finds this NDK.
    ndkVersion = "29.0.14206865"
    namespace = "vn.fluxion.fitnesscircle"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "vn.fluxion.fitnesscircle"
        minSdk = 28
        targetSdk = 37
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        buildConfig = true
    }
}

androidComponents {
    // Inside `buildTypes`, this would count for the release too.
    onVariants(selector().withBuildType("debug")) { it.packaging.jniLibs.keepDebugSymbols.add("**/*.so") }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    constraints {
        // Google sign-in brings 31.1, which has known vulnerabilities.
        implementation("com.google.guava:guava:33.7.2-android")
        // Tauri brings 2.15.3, which has known vulnerabilities. Jackson carries every message to a plugin.
        for (part in listOf("jackson-databind", "jackson-core", "jackson-annotations")) {
            implementation("com.fasterxml.jackson.core:$part:2.18.13")
        }
    }
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
}

apply(from = file("tauri.build.gradle.kts"))

/** For scripts/check-android-libraries.sh: every library in the release, also those that others bring. */
tasks.register("listReleaseLibraries") {
    val libraries = configurations.named("universalReleaseRuntimeClasspath").flatMap { it.incoming.resolutionResult.rootComponent }
    doLast {
        val open = ArrayDeque(listOf(libraries.get()))
        val seen = mutableSetOf<ResolvedComponentResult>()
        while (open.isNotEmpty()) {
            val component = open.removeFirst()
            if (!seen.add(component)) continue
            open += component.dependencies.filterIsInstance<ResolvedDependencyResult>().map { it.selected }
        }
        seen.map { it.id }.filterIsInstance<ModuleComponentIdentifier>()
            .map { "${it.group}:${it.module}:${it.version}" }.sorted().forEach { println("library $it") }
    }
}
