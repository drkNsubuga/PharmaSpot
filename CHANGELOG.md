# Changelog

## 1.6.0

**Everyone should install this update.** It fixes security problems and wrong stock counts.

### Before you update

1. Save a backup from **File > Backup**.
2. In multi-PC shops, update every computer at the same time. Older versions cannot connect to a 1.6 server.

### After you update

1. Log in again. If your password is still `admin`, or is empty, you must choose a new one.
2. **Count your stock and correct it in PharmaSpot.** Earlier versions often did not reduce stock when a customer paid more than the total, and never did for held orders. Your recorded stock may be too high.

### Security

- Every request to the PharmaSpot server now needs a login, and permissions are checked on the server.
- Password hashes are never sent out. Repeated wrong passwords are blocked for 15 minutes.
- Other computers can connect only when this computer is set as the *Network Point of Sale Server*.
- Names typed by users can no longer run as code. Only JPEG, PNG and WEBP images can be uploaded.
- Electron and other components are updated.

### Fixed

- Stock goes down correctly after change is given, after a held order is paid, and when several tills sell at once.
- The sale after a held order no longer replaces it.
- Totals of 1,000,000 or more can be paid from the payment screen.
- Discounts above half the total are recorded correctly.
- Network terminals can connect to the shop server, and tills are no longer blocked during busy periods.
- The settings of a network terminal can be saved. Before, the Save button did nothing.
- A failed barcode search shows a message. Before, the scan button kept spinning.
- Barcodes can start with zero and contain letters.
- Customers can be edited, and permissions can be removed from users.
- Editing a user without typing a password keeps the current password.
- Sales reports still open after a product or user is deleted.
- Restoring a backup waits until every file is written, and first saves a copy of your current data.
- PharmaSpot tells you when a new version is available.

### Changed

- Completed sales can no longer be changed or deleted.
- New order numbers are longer, so tills cannot create the same number.
