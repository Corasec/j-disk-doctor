# J Disk Doctor — contexte pour les sessions de travail

- Langue : l'utilisateur échange en **français** ; docs et interface en français.
- Phase actuelle : **jalon M2 atteint** (Explorateur, Gros fichiers, Caches, panier, corbeille, journal). Prochaine étape à choisir avec l'utilisateur. Lire `docs/SCOPE.md`, `docs/DECISIONS.md`, `docs/BACKLOG.md` avant toute chose.
- Stack : **Rust + Ratatui** (interface terminal pilotable à la souris), binaire `jdd`. L'utilisateur apprend Rust avec ce projet : expliquer les notions Rust nouvelles au fil du code.
- Maquettes validées : `docs/MAQUETTES.md`. Panier, corbeille, « libérer », vue corbeille, onglets Gros fichiers, Caches et Doublons sont faits. Prochaine étape : à choisir avec l'utilisateur (règles Android, système et IDE faites, commandes officielles lançables ; Treemap faite ; onglet Doublons fait (E7-1 à E7-3, E7-6 à E7-8), `o`/`O` ouvrir ou montrer dans le dossier (E2-6) ; pistes : E7-4 dossiers dupliqués, E3-10 copier la commande, E4-8 simulation). Règles de sécurité : `docs/SCOPE.md` § « Règles de sécurité techniques » ; format des règles : `docs/REGLES.md`.
- Méthode de travail souhaitée : discuter et expliquer avant de faire ; l'utilisateur valide les décisions.
- Principes de sécurité non négociables : voir `docs/SCOPE.md` § « Principes ». Jamais de suppression directe pendant le développement sur la vraie machine : tester sur des dossiers jetables.
- Workflow git : `main` est la branche principale. Une branche par feature ou bug (`feat/…`, `fix/…`, `docs/…`), créée depuis `main`. Chaque branche est **poussée** sur GitHub ; une fois le travail fini, merge `--no-ff` dans `main`, **push de `main`**, et seulement ensuite la tâche suivante. Objectif : traçabilité complète en ligne. Détail dans `CONTRIBUTING.md`.
- **Portabilité (D-23)** : outil général pour toute distribution Linux. Ne jamais dimensionner ni coder pour la seule machine de développement (Ubuntu/GNOME/ext4) ; couvrir large (systèmes de fichiers, distributions, terminaux).
- Tests : une tâche de code n'est finie qu'avec des tests **clairs** (règles dans `CONTRIBUTING.md` § Tests).
- Feature future à ne pas perdre : module 8 Snapshot & Migration = transporter son setup de PC en PC par simple copie ou script (voir `docs/SCOPE.md`) ; à discuter en détail le moment venu.
- Tenir à jour les statuts dans `docs/BACKLOG.md` et `docs/DECISIONS.md` au fil du travail.
