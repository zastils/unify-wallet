package org.unify.wallet

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color as AndroidColor
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ContentPaste
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.MenuBook
import androidx.compose.material.icons.filled.AccountBalanceWallet
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.delay
import kotlin.math.roundToInt
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        try { nativeStart(filesDir.absolutePath) } catch (_: Throwable) {}
        setContent { UnifyApp() }
    }

    override fun onStop() {
        super.onStop()
        try {
            val prefs = getSharedPreferences("unify", Context.MODE_PRIVATE)
            if (prefs.getBoolean("auto_lock", true)) {
                val sec = nativeWalletSecurity()
                if (sec.startsWith("crypted|") && sec.endsWith("|unlocked")) nativeLockWallet()
            }
        } catch (_: Throwable) {}
    }

    companion object { init { System.loadLibrary("unify_core") } }
    external fun nativeStart(datadir: String)
    external fun nativeGetStatus(): String
    external fun nativeGetAddresses(): String
    external fun nativeGetAddressBook(): String
    external fun nativeNewAddress(label: String): String
    external fun nativeSetAddressLabel(address: String, label: String): String
    external fun nativeGetTransactions(maxCount: Int): String
    external fun nativeSend(address: String, amount: String): String
    external fun nativeUnlock(passphrase: String, stakingOnly: Boolean): String
    external fun nativeLock(): String
    external fun nativeImportBootstrap(): String
    external fun nativeImportBootstrapFromPath(path: String): String
    external fun nativeImportWalletFromPath(path: String): String
    external fun nativeBackupWallet(): String
    external fun nativeWalletSecurity(): String
    external fun nativeEncryptWallet(passphrase: String): String
    external fun nativeUnlockWallet(passphrase: String): String
    external fun nativeLockWallet(): String
    external fun nativeChangePassphrase(oldPass: String, newPass: String): String
    external fun nativeLoadHeaders(): String
    external fun nativeRescan(): String
}

private val Bg = Color(0xFF0B1118)
private val CardBg = Color(0xFF111A23)
private val Accent = Color(0xFF1FB6E6)
private val Text = Color(0xFF8FD3EE)
private val Muted = Color(0xFF93A7BF)
private val Gold = Color(0xFFF2C18A)
private val Green = Color(0xFF56D38A)
private val Red = Color(0xFFE07070)

data class TxItem(val time: Long, val dir: String, val amount: String, val conf: Int, val hash: String)

private fun fmtAmount(s: String): String {
    return try {
        val v = s.replace(",","").toDouble()
        String.format(java.util.Locale.US, "%,.2f", v)
    } catch (_: Throwable) { s }
}

private fun qrBitmap(text: String, size: Int = 640): Bitmap? {
    return try {
        val bits = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size)
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        for (x in 0 until size) {
            for (y in 0 until size) {
                bmp.setPixel(x, y, if (bits[x, y]) AndroidColor.BLACK else AndroidColor.WHITE)
            }
        }
        bmp
    } catch (_: Throwable) { null }
}

private fun copyText(ctx: Context, label: String, value: String) {
    val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText(label, value))
    Toast.makeText(ctx, "Copied", Toast.LENGTH_SHORT).show()
}

private val DarkColors = darkColorScheme(
    primary = Accent,
    secondary = Gold,
    background = Bg,
    surface = CardBg,
    onPrimary = Color.White,
    onBackground = Color.White,
    onSurface = Color.White,
)

@Composable
fun UnifyApp() {
    MaterialTheme(colorScheme = DarkColors) {
        UnifyAppBody()
    }
}

@Composable
fun UnifyAppBody() {
    val activity = LocalContext.current as MainActivity
    var status by remember { mutableStateOf("0|0.00|0|starting||0.00|0.00") }
    var tab by remember { mutableStateOf(0) }
    val tabs = listOf("Overview", "Receive", "Send", "Txs", "Settings")

    LaunchedEffect(Unit) {
        while (true) {
            status = try { activity.nativeGetStatus() } catch (e: Throwable) { "0|0.00|0|error||0.00|0.00" }
            delay(2000)
        }
    }
    val p = status.split("|")
    val blocks = p.getOrNull(0) ?: "0"
    val balance = p.getOrNull(1) ?: "0.00"
    val connections = p.getOrNull(2) ?: "0"
    val sync = p.getOrNull(3) ?: ""
    val load = p.getOrNull(4) ?: ""
    val stake = p.getOrNull(5) ?: "0.00"
    val unconf = p.getOrNull(6) ?: "0.00"

    val blocksN = blocks.toIntOrNull() ?: 0
    val target = if (load.startsWith("loading")) load.split(" ").lastOrNull()?.toIntOrNull() ?: 0 else 0
    val isParsing = load.startsWith("parsing")
    val isLoading = load.startsWith("loading") || isParsing || (sync == "loading headers") || (sync == "starting")
    val hit100 = target > 0 && blocksN >= target
    val loadedDone = load.startsWith("loaded") || load == "no file" || hit100
    var splashDismissed by remember { mutableStateOf(false) }
    if (loadedDone) splashDismissed = true
    val showSplash = !splashDismissed

    Surface(modifier = Modifier.fillMaxSize(), color = Bg) {
        Box(modifier = Modifier.fillMaxSize()) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(modifier = Modifier.fillMaxWidth().padding(start = 10.dp, end = 4.dp, top = 6.dp, bottom = 0.dp), verticalAlignment = Alignment.CenterVertically) {
                Image(painter = painterResource(id = R.mipmap.ic_launcher), contentDescription = "Unify", modifier = Modifier.size(26.dp))
                Spacer(Modifier.width(4.dp))
                ScrollableTabRow(
                    selectedTabIndex = tab,
                    containerColor = Bg,
                    contentColor = Text,
                    edgePadding = 0.dp,
                    divider = {},
                    modifier = Modifier.weight(1f)
                ) {
                    tabs.forEachIndexed { i, t ->
                        Tab(
                            selected = tab == i,
                            onClick = { tab = i },
                            text = { Text(t, color = if (tab == i) Text else Muted, fontSize = 13.sp, maxLines = 1, softWrap = false) }
                        )
                    }
                }
            }
            Divider(color = Color(0xFF1A2633), thickness = 1.dp)
            Box(modifier = Modifier.fillMaxSize().padding(16.dp)) {
                when (tab) {
                    0 -> OverviewScreen(balance, stake, unconf, sync, load, activity)
                    1 -> ReceiveScreen(activity)
                    2 -> SendScreen(activity, balance)
                    3 -> TransactionsScreen(activity)
                    4 -> NetworkScreen(blocks, connections, sync, load)
                }
            }
        }

        if (showSplash) {
            Box(
                modifier = Modifier.fillMaxSize().background(Bg).clickable { splashDismissed = true },
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(32.dp).fillMaxWidth()) {
                    Image(painter = painterResource(id = R.mipmap.ic_launcher), contentDescription = "Unify", modifier = Modifier.size(88.dp))
                    Spacer(Modifier.height(14.dp))
                    Text("Unify Wallet", color = Text, fontSize = 28.sp, fontWeight = FontWeight.Bold)
                    Text("SPV Lite", color = Gold, fontSize = 13.sp)
                    Spacer(Modifier.height(20.dp))
                    val msg = when {
                        isParsing -> "Reading saved headers..."
                        load.startsWith("loading") && blocksN > 500 -> "Loading blockchain..."
                        load.startsWith("loading") -> "Reading saved headers..."
                        sync == "loading headers" -> "Loading headers..."
                        else -> "Loading wallet..."
                    }
                    Text(msg, color = Muted, fontSize = 14.sp)
                    Spacer(Modifier.height(12.dp))
                    if (target > 0) {
                        val frac = (blocksN.toFloat() / target.toFloat()).coerceIn(0f, 1f)
                        LinearProgressIndicator(progress = { frac }, modifier = Modifier.fillMaxWidth().height(8.dp), color = Accent, trackColor = Color(0xFF16212C))
                        Spacer(Modifier.height(8.dp))
                        Text("$blocksN / $target blocks", color = Color(0xFF66788C), fontSize = 12.sp)
                    } else {
                        LinearProgressIndicator(modifier = Modifier.fillMaxWidth().height(8.dp), color = Accent, trackColor = Color(0xFF16212C))
                        Spacer(Modifier.height(8.dp))
                        Text(if (isParsing) "This can take a moment..." else if (blocksN > 0) "$blocksN blocks" else "Preparing...", color = Color(0xFF66788C), fontSize = 12.sp)
                    }
                }
            }
        }
        }
    }
}

@Composable
fun OverviewScreen(balance: String, stake: String, unconf: String, sync: String, load: String, activity: MainActivity) {
    var recent by remember { mutableStateOf(listOf<TxItem>()) }
    var selected by remember { mutableStateOf<TxItem?>(null) }
    LaunchedEffect(Unit) {
        while (true) {
            recent = try {
                activity.nativeGetTransactions(3).lines().filter { it.isNotBlank() }.map { line ->
                    val p = line.split("\t")
                    TxItem(p.getOrNull(0)?.toLongOrNull() ?: 0L, p.getOrNull(1) ?: "", p.getOrNull(2) ?: "0", p.getOrNull(3)?.toIntOrNull() ?: 0, p.getOrNull(4) ?: "")
                }
            } catch (_: Throwable) { emptyList() }
            delay(3000)
        }
    }
    Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Text("Overview", color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(14.dp))
        Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(18.dp), modifier = Modifier.fillMaxWidth()) {
            Column(Modifier.padding(20.dp)) {
                AmountRow("Balance", "${fmtAmount(balance)} UNIFY", Color.White)
                Spacer(Modifier.height(8.dp))
                AmountRow("Unconfirmed", "${fmtAmount(unconf)} UNIFY", Gold)
                Spacer(Modifier.height(8.dp))
                AmountRow("Stake", "${fmtAmount(stake)} UNIFY", Muted)
                Spacer(Modifier.height(8.dp))
                val total = try {
                    val b = balance.replace(",","").toDouble()
                    val s = stake.replace(",","").toDouble()
                    val u = unconf.replace(",","").toDouble()
                    String.format(java.util.Locale.US, "%,.2f", b + s + u)
                } catch (_: Throwable) { "0.00" }
                AmountRow("Total", "$total UNIFY", Color.White)
            }
        }
        Spacer(Modifier.height(16.dp))
        Text("Recent transactions", color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        Spacer(Modifier.height(8.dp))
        if (recent.isEmpty()) {
            Text("No transactions yet", color = Muted, fontSize = 13.sp)
        } else {
            recent.forEach { tx ->
                val incoming = !tx.amount.trim().startsWith("-")
                val date = if (tx.time > 0) SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(Date(tx.time * 1000)) else ""
                Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clickable { selected = tx }) {
                    Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(if (incoming) "↓" else "↑", color = if (incoming) Green else Red, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text("${fmtAmount(tx.amount)} UNIFY", color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Text(date + " · conf ${tx.conf}", color = Muted, fontSize = 11.sp)
                        }
                    }
                }
            }
        }
        if (load.isNotEmpty() && sync != "ok") {
            Spacer(Modifier.height(12.dp))
            Text(load, color = Muted, fontSize = 11.sp)
        }
    }
    if (selected != null) TxDetailsDialog(selected!!) { selected = null }
}

@Composable
fun ReceiveScreen(activity: MainActivity) {
    val ctx = LocalContext.current
    val prefs = remember { ctx.getSharedPreferences("unify", Context.MODE_PRIVATE) }
    var addresses by remember { mutableStateOf(listOf<String>()) }
    var editing by remember { mutableStateOf<Pair<String,String>?>(null) } // addr,label
    var editLabel by remember { mutableStateOf("") }
    var selectedQr by remember { mutableStateOf<Pair<String,String>?>(null) } // addr,label
    var showUnlock by remember { mutableStateOf(false) }
    var unlockPass by remember { mutableStateOf("") }
    var pendingNewAddress by remember { mutableStateOf(false) }

    fun savedOrder(): List<String> = prefs.getString("recv_order", "")!!.split("\n").filter { it.isNotBlank() }
    fun applyOrder(list: List<String>): List<String> {
        val order = savedOrder()
        val set = list.toSet()
        val ordered = order.filter { it in set }.toMutableList()
        list.forEach { if (it !in ordered) ordered.add(it) }
        return ordered
    }
    fun persistOrder(list: List<String>) { prefs.edit().putString("recv_order", list.joinToString("\n")).apply() }

    fun refresh() {
        val raw = try { activity.nativeGetAddresses().lines().filter { it.isNotBlank() } } catch (_: Throwable) { emptyList() }
        val orderedAddrs = applyOrder(raw.map { it.substringBefore("\t") })
        val byAddr = raw.associateBy { it.substringBefore("\t") }
        addresses = orderedAddrs.map { a -> byAddr[a] ?: a }
    }
    fun createNewAddress() {
        val r = try { activity.nativeNewAddress("") } catch (e: Throwable) { "ERROR:${e.message}" }
        if (r.startsWith("ERROR")) Toast.makeText(ctx, r, Toast.LENGTH_SHORT).show() else refresh()
    }
    LaunchedEffect(Unit) { refresh() }

    if (showUnlock) {
        AlertDialog(
            onDismissRequest = { showUnlock = false; unlockPass = ""; pendingNewAddress = false },
            title = { Text("Unlock wallet") },
            text = {
                Column {
                    Text("Enter your password to continue.", color = Muted, fontSize = 12.sp)
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = unlockPass, onValueChange = { unlockPass = it }, label = { Text("Password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(),
                        colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Accent, unfocusedBorderColor = Color(0xFF2A3A4A), focusedTextColor = Color.White, unfocusedTextColor = Color.White, cursorColor = Accent, focusedLabelColor = Accent, unfocusedLabelColor = Muted))
                }
            },
            confirmButton = { TextButton(onClick = {
                val p = unlockPass
                unlockPass = ""; showUnlock = false
                val r = try { activity.nativeUnlockWallet(p) } catch (e: Throwable) { "ERROR:${e.message}" }
                if (r.startsWith("ERROR")) {
                    Toast.makeText(ctx, r, Toast.LENGTH_SHORT).show()
                    pendingNewAddress = false
                } else if (pendingNewAddress) {
                    pendingNewAddress = false
                    createNewAddress()
                }
            }) { Text("Unlock", color = Accent) } },
            dismissButton = { TextButton(onClick = { showUnlock = false; unlockPass = ""; pendingNewAddress = false }) { Text("Cancel", color = Muted) } }
        )
    }

    if (editing != null) {
        AlertDialog(
            onDismissRequest = { editing = null },
            confirmButton = {
                TextButton(onClick = {
                    val (addr, _) = editing!!
                    val r = try { activity.nativeSetAddressLabel(addr, editLabel) } catch (e: Throwable) { "ERROR:${e.message}" }
                    if (r.startsWith("ERROR")) Toast.makeText(ctx, r, Toast.LENGTH_SHORT).show()
                    editing = null
                    refresh()
                }) { Text("Save", color = Accent) }
            },
            dismissButton = { TextButton(onClick = { editing = null }) { Text("Cancel", color = Muted) } },
            title = { Text("Edit label") },
            text = {
                Column {
                    Text(editing!!.first, color = Muted, fontSize = 11.sp)
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = editLabel, onValueChange = { editLabel = it }, label = { Text("Label") }, singleLine = true)
                }
            }
        )
    }

    if (selectedQr != null) {
        val (addr, lbl) = selectedQr!!
        val bmp = remember(addr) { qrBitmap(addr, 720) }
        AlertDialog(
            onDismissRequest = { selectedQr = null },
            confirmButton = { TextButton(onClick = { copyText(ctx, "address", addr) }) { Text("Copy", color = Accent) } },
            dismissButton = { TextButton(onClick = { selectedQr = null }) { Text("Close", color = Muted) } },
            title = { Text(if (lbl.isNotEmpty()) lbl else "Receive address") },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                    if (bmp != null) {
                        Image(bitmap = bmp.asImageBitmap(), contentDescription = "QR", modifier = Modifier.size(220.dp).background(Color.White, RoundedCornerShape(8.dp)).padding(8.dp))
                        Spacer(Modifier.height(10.dp))
                    }
                    Text(addr, color = Color.White, fontSize = 12.sp)
                }
            }
        )
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text("Receive", color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold)
            Button(onClick = {
                val sec = try { activity.nativeWalletSecurity() } catch (_: Throwable) { "plain|unlocked" }
                if (sec.startsWith("crypted|") && sec.endsWith("|locked")) {
                    pendingNewAddress = true
                    showUnlock = true
                } else {
                    createNewAddress()
                }
            }, colors = ButtonDefaults.buttonColors(containerColor = Accent), contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)) { Text("New") }
        }
        Spacer(Modifier.height(6.dp))
        Text("Long press and drag to reorder", color = Muted, fontSize = 11.sp)
        Spacer(Modifier.height(6.dp))

        val dragState = remember { mutableStateMapOf<String, Float>() }
        var dragging by remember { mutableStateOf<String?>(null) }

        LazyColumn(modifier = Modifier.fillMaxSize()) {
            items(addresses, key = { it.substringBefore("\t") }) { line ->
                val addr = line.substringBefore("\t")
                val label = line.substringAfter("\t", "")
                val offsetY = dragState[addr] ?: 0f
                Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp)
                        .offset { IntOffset(0, offsetY.roundToInt()) }
                        .pointerInput(addr, addresses) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { dragging = addr; dragState[addr] = 0f },
                                onDragEnd = {
                                    val from = addresses.indexOfFirst { it.substringBefore("\t") == addr }
                                    val dy = dragState[addr] ?: 0f
                                    val move = (dy / 90f).roundToInt()
                                    val to = (from + move).coerceIn(0, addresses.lastIndex)
                                    if (from >= 0 && to >= 0 && from != to) {
                                        val m = addresses.toMutableList()
                                        val item = m.removeAt(from)
                                        m.add(to, item)
                                        addresses = m
                                        persistOrder(m.map { it.substringBefore("\t") })
                                    }
                                    dragState.remove(addr)
                                    dragging = null
                                },
                                onDragCancel = { dragState.remove(addr); dragging = null },
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    dragState[addr] = (dragState[addr] ?: 0f) + dragAmount.y
                                    val from = addresses.indexOfFirst { it.substringBefore("\t") == addr }
                                    val dy = dragState[addr] ?: 0f
                                    val move = (dy / 90f).roundToInt()
                                    val to = (from + move).coerceIn(0, addresses.lastIndex)
                                    if (from >= 0 && to >= 0 && from != to) {
                                        val m = addresses.toMutableList()
                                        val item = m.removeAt(from)
                                        m.add(to, item)
                                        addresses = m
                                        dragState.clear()
                                        dragState[addr] = 0f
                                    }
                                }
                            )
                        }
                        .clickable(enabled = dragging == null) { selectedQr = addr to label }
                ) {
                    Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("≡", color = Muted, fontSize = 16.sp)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text(if (label.isNotEmpty()) label else "(no label)", color = if (label.isNotEmpty()) Color.White else Muted, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Spacer(Modifier.height(4.dp))
                            Text(addr, color = Muted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        IconButton(onClick = { copyText(ctx, "address", addr) }) {
                            Icon(Icons.Filled.ContentCopy, contentDescription = "Copy", tint = Accent)
                        }
                        TextButton(onClick = { editing = addr to label; editLabel = label }) { Text("Edit", color = Accent) }
                    }
                }
            }
        }
    }
}

@Composable
fun SendScreen(activity: MainActivity, availableBalance: String) {
    val ctx = LocalContext.current
    var address by remember { mutableStateOf("") }
    var label by remember { mutableStateOf("") }
    var amount by remember { mutableStateOf("") }
    var msg by remember { mutableStateOf("") }
    var showBook by remember { mutableStateOf(false) }
    var confirmSend by remember { mutableStateOf(false) }
    var contacts by remember { mutableStateOf(listOf<Triple<String,String,String>>()) } // addr,label,type
    var sec by remember { mutableStateOf("plain|unlocked") }
    var showUnlock by remember { mutableStateOf(false) }
    var unlockPass by remember { mutableStateOf("") }
    fun refreshSec() { sec = try { activity.nativeWalletSecurity() } catch (_: Throwable) { sec } }
    LaunchedEffect(Unit) { while (true) { refreshSec(); delay(2000) } }
    val isLocked = sec.startsWith("crypted|") && sec.endsWith("|locked")

    fun refreshBook() {
        contacts = try {
            activity.nativeGetAddressBook().lines().filter { it.isNotBlank() }.map { line ->
                val p = line.split("\t")
                Triple(p.getOrNull(0) ?: "", p.getOrNull(1) ?: "", p.getOrNull(2) ?: "")
            }
        } catch (_: Throwable) { emptyList() }
    }
    LaunchedEffect(Unit) { refreshBook() }

    val scanQr = rememberLauncherForActivityResult(ScanContract()) { result ->
        val contents = result.contents?.trim().orEmpty()
        if (contents.isNotEmpty()) {
            // support unify:ADDRESS?amount=... or plain address
            val raw = contents.removePrefix("unify:").removePrefix("UNIFY:")
            val addr = raw.substringBefore("?")
            address = addr
            val amt = Regex("[?&]amount=([^&]+)").find(raw)?.groupValues?.getOrNull(1)
            if (!amt.isNullOrBlank()) amount = amt
            val lbl = Regex("[?&]label=([^&]+)").find(raw)?.groupValues?.getOrNull(1)
            if (!lbl.isNullOrBlank()) label = java.net.URLDecoder.decode(lbl, "UTF-8")
            msg = "Scanned address"
        }
    }

    if (confirmSend) {
        AlertDialog(
            onDismissRequest = { confirmSend = false },
            confirmButton = {
                TextButton(onClick = {
                    confirmSend = false
                    msg = "Sending..."
                    val addr = address.trim()
                    val r = try { activity.nativeSend(addr, amount.trim()) } catch (e: Throwable) { "ERROR:${e.message}" }
                    if (!r.startsWith("ERROR")) {
                        if (label.trim().isNotEmpty() && addr.isNotEmpty()) {
                            try { activity.nativeSetAddressLabel(addr, label.trim()) } catch (_: Throwable) {}
                        }
                        msg = "Sent: $r"
                        amount = ""
                        refreshBook()
                    } else {
                        msg = r
                    }
                }) { Text("Send") }
            },
            dismissButton = { TextButton(onClick = { confirmSend = false }) { Text("Cancel") } },
            title = { Text("Confirm send") },
            text = { Text("Send ${amount.trim()} UNIFY to:\n${address.trim()}") }
        )
    }

    if (showUnlock) {
        AlertDialog(
            onDismissRequest = { showUnlock = false; unlockPass = "" },
            title = { Text("Unlock wallet") },
            text = {
                Column {
                    Text("Enter your password to send.", color = Muted, fontSize = 12.sp)
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = unlockPass, onValueChange = { unlockPass = it }, label = { Text("Password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(),
                        colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Accent, unfocusedBorderColor = Color(0xFF2A3A4A), focusedTextColor = Color.White, unfocusedTextColor = Color.White, cursorColor = Accent, focusedLabelColor = Accent, unfocusedLabelColor = Muted))
                }
            },
            confirmButton = { TextButton(onClick = {
                val p = unlockPass
                unlockPass = ""; showUnlock = false
                msg = try { activity.nativeUnlockWallet(p) } catch (e: Throwable) { "ERROR:${e.message}" }
                refreshSec()
            }) { Text("Unlock", color = Accent) } },
            dismissButton = { TextButton(onClick = { showUnlock = false; unlockPass = "" }) { Text("Cancel", color = Muted) } }
        )
    }

    Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Text("Send", color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(12.dp))
        if (isLocked) {
            Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth()) {
                Column(Modifier.padding(12.dp)) {
                    Text("Wallet is locked. Enter your password to send.", color = Gold, fontSize = 13.sp)
                    Spacer(Modifier.height(8.dp))
                    Button(onClick = { showUnlock = true }, colors = ButtonDefaults.buttonColors(containerColor = Accent)) { Text("Unlock") }
                }
            }
            Spacer(Modifier.height(10.dp))
        }

        OutlinedTextField(value = address, onValueChange = { address = it }, label = { Text("Address") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Accent, unfocusedBorderColor = Color(0xFF2A3A4A), focusedTextColor = Color.White, unfocusedTextColor = Color.White, cursorColor = Accent, focusedLabelColor = Accent, unfocusedLabelColor = Muted))
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(value = label, onValueChange = { label = it }, label = { Text("Label (optional)") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Accent, unfocusedBorderColor = Color(0xFF2A3A4A), focusedTextColor = Color.White, unfocusedTextColor = Color.White, cursorColor = Accent, focusedLabelColor = Accent, unfocusedLabelColor = Muted))
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(value = amount, onValueChange = { amount = it }, label = { Text("Amount (UNIFY)") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            colors = OutlinedTextFieldDefaults.colors(focusedBorderColor = Accent, unfocusedBorderColor = Color(0xFF2A3A4A), focusedTextColor = Color.White, unfocusedTextColor = Color.White, cursorColor = Accent, focusedLabelColor = Accent, unfocusedLabelColor = Muted))
        Spacer(Modifier.height(8.dp))

        val avail = try { availableBalance.replace(",","").toDouble() } catch (_: Throwable) { 0.0 }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedButton(onClick = {
                val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                val clip = cm.primaryClip?.getItemAt(0)?.coerceToText(ctx)?.toString()?.trim().orEmpty()
                if (clip.isNotEmpty()) { address = clip; msg = "Pasted address" } else { msg = "Clipboard is empty" }
            }) { Icon(Icons.Filled.ContentPaste, null, tint = Accent) }
            OutlinedButton(onClick = {
                val opts = ScanOptions()
                opts.setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                opts.setPrompt("Scan a Unify address QR")
                opts.setBeepEnabled(false)
                opts.setOrientationLocked(false)
                scanQr.launch(opts)
            }) { Icon(Icons.Filled.QrCodeScanner, null, tint = Accent) }
            OutlinedButton(onClick = { showBook = !showBook; if (showBook) refreshBook() }) {
                Icon(Icons.Filled.MenuBook, null, tint = Accent)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            "Available: ${fmtAmount(availableBalance)} UNIFY",
            color = Accent,
            fontSize = 13.sp,
            modifier = Modifier.clickable {
                if (avail > 0.0) {
                    amount = String.format(java.util.Locale.US, "%.8f", avail).trimEnd('0').trimEnd('.')
                    msg = "Max amount filled (leave some for fee)"
                } else msg = "No available balance"
            }
        )

        Spacer(Modifier.height(12.dp))

        Button(onClick = {
            val a = address.trim()
            val amt = amount.trim().replace(",", ".")
            val amtVal = amt.toDoubleOrNull()
            when {
                isLocked -> msg = "ERROR:Wallet is locked. Unlock it on the Network page."
                a.isEmpty() -> msg = "ERROR:Address is required"
                amtVal == null || amtVal <= 0.0 -> msg = "ERROR:Enter a valid amount"
                else -> { amount = amt; confirmSend = true }
            }
        }, colors = ButtonDefaults.buttonColors(containerColor = Accent), enabled = !isLocked) { Text("Send") }

        if (msg.isNotEmpty()) { Spacer(Modifier.height(10.dp)); Text(msg, color = if (msg.startsWith("ERROR")) Red else Green, fontSize = 12.sp) }

    }

    if (showBook) {
        val shown = contacts.filter { it.first.isNotBlank() }
            .sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.second.ifBlank { "~" } })
        AlertDialog(
            onDismissRequest = { showBook = false },
            confirmButton = { TextButton(onClick = { showBook = false }) { Text("Close", color = Accent) } },
            title = { Text("Address book") },
            text = {
                if (shown.isEmpty()) {
                    Text("No saved addresses yet", color = Muted, fontSize = 13.sp)
                } else {
                    LazyColumn(modifier = Modifier.heightIn(max = 360.dp)) {
                        items(shown) { (addr, lbl, kind) ->
                            Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp),
                                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clickable {
                                    address = addr
                                    label = lbl
                                    msg = "Address selected"
                                    showBook = false
                                }) {
                                Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(if (lbl.isNotEmpty()) lbl else "(no label)", color = if (lbl.isNotEmpty()) Color.White else Muted, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                        Spacer(Modifier.height(2.dp))
                                        Text(addr, color = Muted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                    Spacer(Modifier.width(8.dp))
                                    Text(if (kind == "recv") "Receive" else "Send", color = Muted, fontSize = 11.sp)
                                }
                            }
                        }
                    }
                }
            }
        )
    }
}

@Composable
fun TxDetailsDialog(tx: TxItem, onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    val date = if (tx.time > 0) SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.getDefault()).format(Date(tx.time * 1000)) else ""
    AlertDialog(
        onDismissRequest = onDismiss,
        confirmButton = { TextButton(onClick = onDismiss) { Text("Close") } },
        dismissButton = {
            TextButton(onClick = { copyText(ctx, "txid", tx.hash) }) { Text("Copy TXID") }
        },
        title = { Text("Transaction details") },
        text = {
            Column {
                InfoRow("Amount", "${fmtAmount(tx.amount)} UNIFY")
                InfoRow("Date", date)
                InfoRow("Confirmations", tx.conf.toString())
                InfoRow("Type", tx.dir)
                Spacer(Modifier.height(8.dp))
                Text("Tx ID", color = Muted, fontSize = 12.sp)
                Text(tx.hash, color = Color.White, fontSize = 11.sp)
            }
        }
    )
}

@Composable
fun TransactionsScreen(activity: MainActivity) {
    var txs by remember { mutableStateOf(listOf<TxItem>()) }
    var selected by remember { mutableStateOf<TxItem?>(null) }
    LaunchedEffect(Unit) {
        while (true) {
            txs = try {
                activity.nativeGetTransactions(200).lines().filter { it.isNotBlank() }.map { line ->
                    val p = line.split("\t")
                    TxItem(p.getOrNull(0)?.toLongOrNull() ?: 0L, p.getOrNull(1) ?: "", p.getOrNull(2) ?: "0", p.getOrNull(3)?.toIntOrNull() ?: 0, p.getOrNull(4) ?: "")
                }
            } catch (_: Throwable) { emptyList() }
            delay(3000)
        }
    }
    Column(modifier = Modifier.fillMaxSize()) {
        Text("Transactions", color = Text, fontSize = 20.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
        LazyColumn(modifier = Modifier.fillMaxSize()) {
            items(txs) { tx ->
                val incoming = !tx.amount.trim().startsWith("-")
                val date = if (tx.time > 0) SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(Date(tx.time * 1000)) else ""
                Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clickable { selected = tx }) {
                    Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(if (incoming) "↓" else "↑", color = if (incoming) Green else Red, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text("${fmtAmount(tx.amount)} UNIFY", color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Text(date + " · conf ${tx.conf}", color = Muted, fontSize = 11.sp)
                        }
                    }
                }
            }
        }
    }
    if (selected != null) TxDetailsDialog(selected!!) { selected = null }
}

private fun copyUriToCache(ctx: Context, uri: android.net.Uri, nameHint: String): String? {
    return try {
        val input = ctx.contentResolver.openInputStream(uri) ?: return null
        val safe = nameHint.replace(Regex("[^A-Za-z0-9._-]"), "_").ifEmpty { "import.bin" }
        val outFile = java.io.File(ctx.cacheDir, safe)
        input.use { ins -> outFile.outputStream().use { outs -> ins.copyTo(outs) } }
        outFile.absolutePath
    } catch (_: Throwable) { null }
}

@Composable
private fun SectionCard(title: String, subtitle: String = "", content: @Composable ColumnScope.() -> Unit) {
    var open by remember { mutableStateOf(false) }
    Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth().clickable { open = true }) {
        Row(Modifier.padding(16.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title, color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                if (subtitle.isNotEmpty()) Text(subtitle, color = Muted, fontSize = 11.sp)
            }
            Text("›", color = Accent, fontSize = 20.sp, fontWeight = FontWeight.Bold)
        }
    }
    if (open) {
        AlertDialog(
            onDismissRequest = { open = false },
            confirmButton = { TextButton(onClick = { open = false }) { Text("Close", color = Accent) } },
            title = { Text(title) },
            text = {
                Column(modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
                    if (subtitle.isNotEmpty()) {
                        Text(subtitle, color = Muted, fontSize = 12.sp)
                        Spacer(Modifier.height(12.dp))
                    }
                    content()
                }
            }
        )
    }
}

@Composable
fun NetworkScreen(blocks: String, connections: String, sync: String, load: String) {
    val ctx = LocalContext.current
    val activity = ctx as MainActivity
    var msg by remember { mutableStateOf("") }
    var sec by remember { mutableStateOf("plain|unlocked") }
    var showEncrypt by remember { mutableStateOf(false) }
    var showUnlock by remember { mutableStateOf(false) }
    var showChange by remember { mutableStateOf(false) }
    var showBackupReminder by remember { mutableStateOf(false) }
    var pass1 by remember { mutableStateOf("") }
    var pass2 by remember { mutableStateOf("") }
    var pass3 by remember { mutableStateOf("") }

    val prefs = remember { ctx.getSharedPreferences("unify", Context.MODE_PRIVATE) }
    var autoLock by remember { mutableStateOf(prefs.getBoolean("auto_lock", true)) }
    fun refreshSec() { sec = try { activity.nativeWalletSecurity() } catch (_: Throwable) { "plain|unlocked" } }
    LaunchedEffect(Unit) { while (true) { refreshSec(); delay(3000) } }
    val isCrypted = sec.startsWith("crypted|")
    val isLocked = sec.endsWith("|locked")

    val pickBootstrap = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val path = copyUriToCache(ctx, uri, "bootstrap")
            msg = if (path == null) "ERROR:could not read file" else try { activity.nativeImportBootstrapFromPath(path) } catch (e: Throwable) { "ERROR:${e.message}" }
        }
    }
    val pickWallet = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val path = copyUriToCache(ctx, uri, "wallet.dat")
            msg = if (path == null) "ERROR:could not read file" else try { activity.nativeImportWalletFromPath(path) } catch (e: Throwable) { "ERROR:${e.message}" }
        }
    }
    val saveWalletBackup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) {
            msg = try {
                val src = File(ctx.filesDir, "wallet.dat")
                if (!src.exists()) "ERROR:wallet.dat not found"
                else {
                    ctx.contentResolver.openOutputStream(uri)?.use { out -> src.inputStream().use { inp -> inp.copyTo(out) } }
                        ?: throw IllegalStateException("Could not open output")
                    "Backup saved"
                }
            } catch (e: Throwable) { "ERROR:${e.message}" }
        }
    }

    if (showEncrypt) {
        AlertDialog(onDismissRequest = { showEncrypt = false; pass1=""; pass2="" },
            title = { Text("Encrypt wallet") },
            text = {
                Column {
                    Text("Set a passphrase. Back up your wallet first.", color = Muted, fontSize = 12.sp)
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = pass1, onValueChange = { pass1 = it }, label = { Text("Passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = pass2, onValueChange = { pass2 = it }, label = { Text("Confirm passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                }
            },
            confirmButton = { TextButton(onClick = {
                if (pass1 != pass2) { msg = "ERROR:passphrases do not match"; pass1=""; pass2=""; showEncrypt=false }
                else {
                    val p = pass1
                    pass1=""; pass2=""; showEncrypt=false
                    msg = "Encrypting wallet..."
                    Thread {
                        val r = try { activity.nativeEncryptWallet(p) } catch (e: Throwable) { "ERROR:${e.message}" }
                        activity.runOnUiThread {
                            msg = r
                            refreshSec()
                            if (r.startsWith("OK")) showBackupReminder = true
                        }
                    }.start()
                }
            }) { Text("Encrypt") } },
            dismissButton = { TextButton(onClick = { showEncrypt=false; pass1=""; pass2="" }) { Text("Cancel") } })
    }
    if (showUnlock) {
        AlertDialog(onDismissRequest = { showUnlock = false; pass1="" },
            title = { Text("Unlock wallet") },
            text = { OutlinedTextField(value = pass1, onValueChange = { pass1 = it }, label = { Text("Passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation()) },
            confirmButton = { TextButton(onClick = {
                msg = try { activity.nativeUnlockWallet(pass1) } catch (e: Throwable) { "ERROR:${e.message}" }; refreshSec(); pass1=""; showUnlock=false
            }) { Text("Unlock") } },
            dismissButton = { TextButton(onClick = { showUnlock=false; pass1="" }) { Text("Cancel") } })
    }
    if (showChange) {
        AlertDialog(onDismissRequest = { showChange = false; pass1=""; pass2=""; pass3="" },
            title = { Text("Update password") },
            text = {
                Column {
                    OutlinedTextField(value = pass1, onValueChange = { pass1 = it }, label = { Text("Current passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = pass2, onValueChange = { pass2 = it }, label = { Text("New passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(value = pass3, onValueChange = { pass3 = it }, label = { Text("Confirm new passphrase") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                }
            },
            confirmButton = { TextButton(onClick = {
                if (pass2 != pass3) { msg = "ERROR:new passphrases do not match" }
                else { msg = try { activity.nativeChangePassphrase(pass1, pass2) } catch (e: Throwable) { "ERROR:${e.message}" }; refreshSec() }
                pass1=""; pass2=""; pass3=""; showChange=false
            }) { Text("Change") } },
            dismissButton = { TextButton(onClick = { showChange=false; pass1=""; pass2=""; pass3="" }) { Text("Cancel") } })
    }

    if (showBackupReminder) {
        AlertDialog(
            onDismissRequest = { showBackupReminder = false },
            title = { Text("Back up your wallet") },
            text = { Text("Your wallet was encrypted. Make a backup now and store it safely. You will need your password to use it.", color = Muted, fontSize = 13.sp) },
            confirmButton = {
                TextButton(onClick = {
                    showBackupReminder = false
                    val name = "unify-wallet-backup-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date()) + ".dat"
                    saveWalletBackup.launch(name)
                }) { Text("Back up now", color = Accent) }
            },
            dismissButton = { TextButton(onClick = { showBackupReminder = false }) { Text("Later", color = Muted) } }
        )
    }

    Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Text("Settings", color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(14.dp))

        Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(18.dp), modifier = Modifier.fillMaxWidth()) {
            Column(Modifier.padding(18.dp)) {
                InfoRow("Blocks", blocks)
                InfoRow("Connections", connections)
                InfoRow("Status", sync.ifEmpty { "..." })
                InfoRow("Node", "62.83.182.165")
            }
        }

        Spacer(Modifier.height(14.dp))
        SectionCard("Security", if (!isCrypted) "Encrypt and protect your wallet" else if (isLocked) "Wallet is Encrypted (locked)" else "Wallet is Encrypted (unlocked)") {
            if (!isCrypted) {
                Button(onClick = { showEncrypt = true }, colors = ButtonDefaults.buttonColors(containerColor = Accent), modifier = Modifier.fillMaxWidth()) { Text("Encrypt wallet") }
            } else {
                if (isLocked) {
                    Button(onClick = { showUnlock = true }, colors = ButtonDefaults.buttonColors(containerColor = Accent), modifier = Modifier.fillMaxWidth()) { Text("Unlock") }
                } else {
                    OutlinedButton(onClick = { msg = try { activity.nativeLockWallet() } catch (e: Throwable) { "ERROR:${e.message}" }; refreshSec() }, modifier = Modifier.fillMaxWidth()) { Text("Lock", color = Accent) }
                }
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = { showChange = true }, modifier = Modifier.fillMaxWidth()) { Text("Update password", color = Accent) }
                Spacer(Modifier.height(10.dp))
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Auto-lock on background", color = Color.White, fontSize = 13.sp)
                        Text("Lock wallet when app leaves screen", color = Muted, fontSize = 11.sp)
                    }
                    Switch(checked = autoLock, onCheckedChange = {
                        autoLock = it
                        prefs.edit().putBoolean("auto_lock", it).apply()
                    })
                }
            }
        }

        Spacer(Modifier.height(10.dp))
        SectionCard("Bootstrap", "Import SPV bootstrap headers") {
            OutlinedButton(onClick = { pickBootstrap.launch(arrayOf("*/*")) },
                modifier = Modifier.fillMaxWidth()) { Text("Import bootstrap file", color = Accent) }
        }

        Spacer(Modifier.height(10.dp))
        SectionCard("Wallet", "Import or back up wallet") {
            OutlinedButton(onClick = { pickWallet.launch(arrayOf("*/*")) },
                modifier = Modifier.fillMaxWidth()) { Text("Import wallet", color = Accent) }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = {
                val name = "unify-wallet-backup-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date()) + ".dat"
                saveWalletBackup.launch(name)
            }, modifier = Modifier.fillMaxWidth()) { Text("Backup wallet", color = Accent) }
        }

        Spacer(Modifier.height(10.dp))
        SectionCard("Advanced", "Troubleshooting tools") {
            OutlinedButton(onClick = { msg = try { activity.nativeRescan() } catch (e: Throwable) { "ERROR:${e.message}" } },
                modifier = Modifier.fillMaxWidth()) { Text("Rescan SPV", color = Accent) }
        }

        Spacer(Modifier.height(10.dp))
        SectionCard("About", "App info") {
            InfoRow("Version", "1.3.0.5-spv")
            InfoRow("Wallet", "Unify SPV Lite")
            InfoRow("Network", "Mainnet")
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("Support", color = Muted, fontSize = 13.sp)
                Text("GitHub", color = Accent, fontSize = 13.sp, fontWeight = FontWeight.Medium,
                    modifier = Modifier.clickable {
                        try { ctx.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/zastils/unify-wallet"))) } catch (_: Throwable) {}
                    })
            }
        }

        if (msg.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            Card(colors = CardDefaults.cardColors(containerColor = CardBg), shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth()) {
                Text(msg, color = if (msg.startsWith("ERROR")) Red else Green, fontSize = 12.sp, modifier = Modifier.padding(12.dp))
            }
        }
    }
}

@Composable private fun AmountRow(label: String, value: String, valueColor: Color) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = Muted, fontSize = 13.sp)
        Text(value, color = valueColor, fontSize = 13.sp, fontWeight = FontWeight.Medium)
    }
}
@Composable private fun InfoRow(label: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label, color = Muted, fontSize = 13.sp)
        Text(value, color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Medium)
    }
}
