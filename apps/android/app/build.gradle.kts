import java.io.File
import java.util.Properties

plugins {
    id("com.android.application")
}

val keystorePropertiesFile = rootProject.file("keystore.properties")
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.isFile) {
        keystorePropertiesFile.inputStream().use { load(it) }
    }
}

fun resolveSigningSetting(envName: String, propName: String): String? {
    val envVal = System.getenv(envName)?.trim()
    if (!envVal.isNullOrEmpty()) {
        return envVal
    }
    val propVal = keystoreProperties.getProperty(propName)?.trim()
    return propVal?.takeIf { it.isNotEmpty() }
}

fun resolveKeystoreFile(rawPath: String?): File? {
    val trimmed = rawPath?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    val candidate = File(trimmed)
    return if (candidate.isAbsolute) candidate else rootProject.file(trimmed)
}

fun computeVersionCode(versionName: String): Int {
    val clean = versionName.trim().removePrefix("v").substringBefore("-")
    val parts = clean.split(".")
    val major = parts.getOrNull(0)?.toIntOrNull() ?: 0
    val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
    val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
    return maxOf(1, major * 10000 + minor * 100 + patch)
}

val releaseStoreFile = resolveKeystoreFile(resolveSigningSetting("VELODESK_KEYSTORE_PATH", "storeFile"))
val releaseStorePassword = resolveSigningSetting("VELODESK_KEYSTORE_PASSWORD", "storePassword")
val releaseKeyAlias = resolveSigningSetting("VELODESK_KEY_ALIAS", "keyAlias")
val releaseKeyPassword = resolveSigningSetting("VELODESK_KEY_PASSWORD", "keyPassword")

val hasReleaseSigning = releaseStoreFile?.isFile == true &&
    !releaseStorePassword.isNullOrEmpty() &&
    !releaseKeyAlias.isNullOrEmpty() &&
    !releaseKeyPassword.isNullOrEmpty()

val resolvedVersionName = System.getenv("VELODESK_VERSION_NAME")
    ?.trim()
    ?.removePrefix("v")
    ?.takeIf { it.isNotEmpty() }
    ?: "0.2.0"

val resolvedVersionCode = System.getenv("VELODESK_VERSION_CODE")
    ?.trim()
    ?.toIntOrNull()
    ?.takeIf { it > 0 }
    ?: computeVersionCode(resolvedVersionName)

android {
    namespace = "io.velodesk.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.velodesk.android"
        minSdk = 26
        targetSdk = 35
        versionCode = resolvedVersionCode
        versionName = resolvedVersionName
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = releaseStoreFile
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    lint {
        checkReleaseBuilds = false
        abortOnError = false
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        buildConfig = true
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.webkit:webkit:1.12.1")
}
