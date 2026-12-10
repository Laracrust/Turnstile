/**
 * Mock Cloudflare Turnstile api.js
 *
 * Replaces the real https://challenges.cloudflare.com/turnstile/v0/api.js in
 * browser tests so that:
 *  - No real network call is made.
 *  - Tests can programmatically trigger the callback / expired-callback /
 *    error-callback on demand via window.__turnstileMock helpers.
 *  - Every call to turnstile.render() / reset() / remove() / getResponse() is
 *    recorded so browser test assertions can inspect the calls.
 *
 * Usage from a Pest browser test:
 *   // Simulate a successful verification
 *   $page->script("window.__turnstileMock.solve(0, 'mock-token-abc')");
 *
 *   // Simulate a token expiry
 *   $page->script("window.__turnstileMock.expire(0)");
 *
 *   // Simulate an error
 *   $page->script("window.__turnstileMock.error(0, '110200')");
 *
 *   // Assert render() was called exactly once
 *   $page->script("return window.__turnstileMock.renderCount()");  // => 1
 *
 *   // Assert reset() was called for widget 0
 *   $page->script("return window.__turnstileMock.resetCount(0)");  // => 1
 */
(function (window) {
    'use strict';

    /** Incremental widget-id counter */
    let nextId = 0;

    /**
     * Internal registry: widgetId -> { container, options, token, resetCount }
     *
     * @type {Map<number, {container: Element, options: object, token: string|null, resetCount: number}>}
     */
    const widgets = new Map();

    // -------------------------------------------------------------------------
    // Public turnstile API (mirrors the real SDK surface)
    // -------------------------------------------------------------------------
    const turnstile = {
        /**
         * Render a Turnstile widget inside the given container.
         *
         * @param {string|Element} container  CSS selector or DOM element.
         * @param {object}         options    Widget options (sitekey, callback, …).
         * @returns {number}                  Widget ID.
         */
        render(container, options = {}) {
            const el =
                typeof container === 'string'
                    ? document.querySelector(container)
                    : container;

            if (!el) {
                throw new Error(
                    `[Turnstile Mock] render(): element not found – "${container}"`
                );
            }

            const id = nextId++;

            // Stamp a visible placeholder so browser tests can assert the widget mounted.
            const placeholder = document.createElement('div');
            placeholder.setAttribute('data-turnstile-mock-widget-id', String(id));
            placeholder.setAttribute('data-turnstile-mock-state', 'pending');
            placeholder.style.cssText =
                'width:300px;height:65px;background:#f5f5f5;border:1px solid #ccc;' +
                'display:flex;align-items:center;justify-content:center;font-size:13px;';
            placeholder.textContent = '[Mock Turnstile Widget #' + id + ']';
            el.appendChild(placeholder);

            widgets.set(id, {
                container: el,
                placeholder,
                options,
                token: null,
                resetCount: 0,
            });

            // Call an onload callback if the caller supplied one.
            if (typeof options['before-interactive-callback'] === 'function') {
                options['before-interactive-callback']();
            }

            return id;
        },

        /**
         * Reset a previously rendered widget, clearing its token.
         *
         * @param {number} [widgetId]  Omit to reset the first (and only) widget.
         */
        reset(widgetId) {
            const id = widgetId !== undefined ? widgetId : (nextId > 0 ? 0 : null);
            const widget = widgets.get(id);
            if (!widget) return;

            widget.token = null;
            widget.resetCount++;
            widget.placeholder.setAttribute('data-turnstile-mock-state', 'pending');
            widget.placeholder.textContent =
                '[Mock Turnstile Widget #' + id + ' – reset]';
        },

        /**
         * Remove a widget from the DOM and registry.
         *
         * @param {number} widgetId
         */
        remove(widgetId) {
            const widget = widgets.get(widgetId);
            if (!widget) return;
            if (widget.placeholder.parentNode) {
                widget.placeholder.parentNode.removeChild(widget.placeholder);
            }
            widgets.delete(widgetId);
        },

        /**
         * Return the response token for a widget, or '' if not yet solved.
         *
         * @param {number} [widgetId]
         * @returns {string}
         */
        getResponse(widgetId) {
            const id = widgetId !== undefined ? widgetId : 0;
            const widget = widgets.get(id);
            return (widget && widget.token) ? widget.token : '';
        },

        /**
         * Return whether the widget response is still valid (not expired).
         *
         * @param {number} [widgetId]
         * @returns {boolean}
         */
        isExpired(widgetId) {
            const id = widgetId !== undefined ? widgetId : 0;
            const widget = widgets.get(id);
            return !widget || !widget.token;
        },
    };

    // -------------------------------------------------------------------------
    // Test-helper namespace – accessible from Dusk via browser->script()
    // -------------------------------------------------------------------------
    const mock = {
        /**
         * Simulate a successful challenge completion for a widget.
         *
         * @param {number} widgetId
         * @param {string} [token]  Defaults to a predictable dummy token.
         */
        solve(widgetId, token) {
            const widget = widgets.get(widgetId);
            if (!widget) {
                throw new Error('[Turnstile Mock] solve(): unknown widget id ' + widgetId);
            }
            token = token || ('mock-token-' + widgetId + '-' + Date.now());
            widget.token = token;
            widget.placeholder.setAttribute('data-turnstile-mock-state', 'solved');
            widget.placeholder.textContent =
                '[Mock Turnstile #' + widgetId + ' – solved: ' + token + ']';

            if (typeof widget.options.callback === 'function') {
                widget.options.callback(token);
            }
        },

        /**
         * Simulate a token expiry for a widget.
         *
         * @param {number} widgetId
         */
        expire(widgetId) {
            const widget = widgets.get(widgetId);
            if (!widget) {
                throw new Error('[Turnstile Mock] expire(): unknown widget id ' + widgetId);
            }
            widget.token = null;
            widget.placeholder.setAttribute('data-turnstile-mock-state', 'expired');
            widget.placeholder.textContent =
                '[Mock Turnstile #' + widgetId + ' – expired]';

            if (typeof widget.options['expired-callback'] === 'function') {
                widget.options['expired-callback']();
            }
        },

        /**
         * Simulate an error for a widget.
         *
         * @param {number} widgetId
         * @param {string} [errorCode]  Defaults to '110200' (generic error).
         */
        error(widgetId, errorCode) {
            const widget = widgets.get(widgetId);
            if (!widget) {
                throw new Error('[Turnstile Mock] error(): unknown widget id ' + widgetId);
            }
            errorCode = errorCode || '110200';
            widget.token = null;
            widget.placeholder.setAttribute('data-turnstile-mock-state', 'error');
            widget.placeholder.textContent =
                '[Mock Turnstile #' + widgetId + ' – error: ' + errorCode + ']';

            if (typeof widget.options['error-callback'] === 'function') {
                widget.options['error-callback'](errorCode);
            }
        },

        // ------------------------------------------------------------------
        // Inspection helpers
        // ------------------------------------------------------------------

        /** Total number of widgets rendered so far (includes removed ones). */
        renderCount() {
            return nextId;
        },

        /** Number of times reset() was called for a specific widget. */
        resetCount(widgetId) {
            const widget = widgets.get(widgetId);
            return widget ? widget.resetCount : 0;
        },

        /** Current token for a widget, or null. */
        tokenFor(widgetId) {
            const widget = widgets.get(widgetId);
            return (widget && widget.token) || null;
        },

        /** Current mock state string for a widget ('pending'|'solved'|'expired'|'error'). */
        stateOf(widgetId) {
            const widget = widgets.get(widgetId);
            if (!widget) return null;
            return widget.placeholder.getAttribute('data-turnstile-mock-state');
        },

        /** Reset the whole mock registry (call between tests). */
        __reset() {
            widgets.forEach((w) => {
                if (w.placeholder.parentNode) {
                    w.placeholder.parentNode.removeChild(w.placeholder);
                }
            });
            widgets.clear();
            nextId = 0;
        },
    };

    // -------------------------------------------------------------------------
    // Expose on window
    // -------------------------------------------------------------------------
    window.turnstile = turnstile;
    window.__turnstileMock = mock;

    // Fire the onload callback registered on the <script> tag itself (the real
    // API does this so that callers using data-onload="myFn" get notified).
    const scriptEl = document.currentScript;
    if (scriptEl) {
        const onload = scriptEl.getAttribute('data-onload');
        if (onload && typeof window[onload] === 'function') {
            window[onload]();
        }
    }

    // Also dispatch a custom event that interested parties can listen for.
    window.dispatchEvent(new Event('turnstile-mock-loaded'));
})(window);
