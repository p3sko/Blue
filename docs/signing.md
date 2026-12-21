# Signer Blue gratuitement avec SignPath

Objectif : faire disparaître l'avertissement « Windows a protégé votre ordinateur ». SignPath Foundation signe gratuitement les projets open source.

## Ce qui est déjà prêt

- Licence open source : MIT (`LICENSE`).
- Dépôt public : https://github.com/p3sko/Blue
- Build automatique sur GitHub : `.github/workflows/build.yml` fabrique `Blue-Setup.exe` à chaque tag `vX.Y.Z` (et à la main depuis l'onglet Actions).
- Politique de signature dans le README (rôles, confidentialité).

## Ce que tu dois faire (une seule fois)

1. Remplir la demande sur https://signpath.org/apply avec le dépôt `p3sko/Blue`. Description courte : « Lightweight League of Legends companion for Windows (builds, item advice, objective timers), MIT licensed. »
2. Attendre leur réponse par e-mail (ils vérifient le projet à la main).
3. Une fois accepté, dans SignPath : installer leur application GitHub sur le dépôt, puis créer un jeton d'API.
4. Dans GitHub, Settings > Secrets and variables > Actions : ajouter `SIGNPATH_API_TOKEN` (le jeton) et `SIGNPATH_ORGANIZATION_ID`.
5. Me dire que c'est fait : j'ajoute l'étape de signature au workflow et la phrase obligatoire au README.

## L'étape à ajouter au workflow après acceptation

```yaml
      - uses: actions/upload-artifact@v4
        id: upload
        with:
          name: Blue-Setup
          path: Blue-Setup.exe
      - uses: signpath/github-action-submit-signing-request@v1
        with:
          api-token: ${{ secrets.SIGNPATH_API_TOKEN }}
          organization-id: ${{ secrets.SIGNPATH_ORGANIZATION_ID }}
          project-slug: blue
          signing-policy-slug: release-signing
          github-artifact-id: ${{ steps.upload.outputs.artifact-id }}
          wait-for-completion: true
          output-artifact-directory: signed
```

Phrase à ajouter au README une fois accepté : « Free code signing provided by SignPath.io, certificate by SignPath Foundation. »
