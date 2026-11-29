package net.breezeclient.handoff

import androidx.core.content.FileProvider

// Its own class, so it never clashes with another FileProvider in the app's
// merged manifest (providers are merged by class name).
class HandoffFileProvider : FileProvider()
