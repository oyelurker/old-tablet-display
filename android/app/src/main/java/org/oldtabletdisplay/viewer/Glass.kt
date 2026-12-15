package org.oldtabletdisplay.viewer

import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.Shader
import android.graphics.drawable.Drawable
import android.util.TypedValue
import android.view.View
import android.widget.TextView

internal fun View.prepareGlass() {
    val density = resources.displayMetrics.density
    val logo = requireNotNull(context.getDrawable(R.drawable.display_mark))
    val size = (44 * density).toInt()
    logo.setBounds(0, 0, size, size)
    findViewById<TextView>(R.id.brand).setCompoundDrawablesRelative(logo, null, null, null)

    val art = findViewById<View>(R.id.screens)
    val panel = findViewById<View>(R.id.pairing)
    panel.background = GlassPanel(panel, density)
    val code = findViewById<TextView>(R.id.code)
    val preferred = code.textSize
    val sample = code.paint.measureText("0000 0000")
    addOnLayoutChangeListener { _, l, t, r, b, ol, ot, oldRight, ob ->
        val width = r - l
        val height = b - t
        if (width == oldRight - ol && height == ob - ot) return@addOnLayoutChangeListener
        art.layoutParams = art.layoutParams.apply {
            this.height = minOf(width * .30f, height * .44f).toInt()
        }
        val available = width - (32 * density).toInt()
        val card = minOf(available, maxOf(540 * density, width * .65f).toInt())
        panel.layoutParams = panel.layoutParams.apply { this.width = card }
        val space = (card - panel.paddingLeft - panel.paddingRight).coerceAtLeast(1)
        code.setTextSize(TypedValue.COMPLEX_UNIT_PX, preferred * minOf(1f, space * .95f / sample))
    }
}

// Bitmap shader clips the baked reflections even on software-rendered API 21 views.
private class GlassPanel(view: View, private val density: Float) : Drawable() {
    private val bitmap = BitmapFactory.decodeResource(view.resources, R.drawable.panel)
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
        shader = BitmapShader(bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    }
    private val rim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = density
        color = 0xff94969c.toInt()
    }

    override fun onBoundsChange(bounds: Rect) {
        fill.shader.setLocalMatrix(Matrix().apply {
            setScale(bounds.width().toFloat() / bitmap.width, bounds.height().toFloat() / bitmap.height)
        })
    }

    override fun draw(canvas: Canvas) {
        val radius = 44 * density
        val inset = density / 2
        for (paint in listOf(fill, rim)) {
            canvas.drawRoundRect(inset, inset, bounds.right - inset, bounds.bottom - inset,
                radius, radius, paint)
        }
    }

    override fun setAlpha(alpha: Int) {
        fill.alpha = alpha
        rim.alpha = alpha
        invalidateSelf()
    }

    override fun setColorFilter(filter: ColorFilter?) {
        fill.colorFilter = filter
        invalidateSelf()
    }

    override fun getOpacity() = PixelFormat.TRANSLUCENT
}
