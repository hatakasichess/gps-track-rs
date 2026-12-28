// Lets Node run the vendored app files unchanged: they use bundler-style imports without ".ts".
import { registerHooks } from 'node:module';

const EMPTY_TRANSLATIONS = 'data:text/javascript,export const TRANSLATIONS = {};';

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (context.parentURL?.includes('/ts/vendor/')) {
      if (specifier === '../i18n/translations') return { url: EMPTY_TRANSLATIONS, shortCircuit: true };
      if (specifier === './geo') return nextResolve('./geo.ts', context);
    }
    return nextResolve(specifier, context);
  }
});
